//! The Preview menu's sources: a caption, then "Include <source>" per layer of the session preview, checked while
//! it is in the preview, above Reset Preview. They follow the preview's state in place (`show_preview_sources`);
//! the palette lists the same items (`with_preview_sources`).

use tauri::menu::{
    CheckMenuItem, CheckMenuItemBuilder, IsMenuItem, MenuItemBuilder, MenuItemKind, Submenu,
};
use tauri::{AppHandle, Manager, Wry};

use super::items::{MENUS, PREVIEW_MENU};
use super::palette::MenuCommand;
use crate::preview::PreviewLayer;
use crate::preview::commands::INCLUDE_PREFIX;
use crate::state::AppState;

pub const SUBMENU_ID: &str = "menu:preview";
const CAPTION_ID: &str = "menu:preview:caption";
const CAPTION: &str = "Preview a New Session With";

fn label(layer: &PreviewLayer) -> String {
    format!("Include {}", layer.label)
}

fn command(layer: &PreviewLayer) -> String {
    format!("{INCLUDE_PREFIX}{}", layer.key)
}

fn check_item(app: &AppHandle, layer: &PreviewLayer) -> tauri::Result<CheckMenuItem<Wry>> {
    CheckMenuItemBuilder::with_id(command(layer), label(layer))
        .checked(layer.on)
        .build(app)
}

/// The caption and one check item per source, as the menu starts.
pub fn source_items(app: &AppHandle) -> tauri::Result<Vec<Box<dyn IsMenuItem<Wry>>>> {
    let caption = MenuItemBuilder::with_id(CAPTION_ID, CAPTION)
        .enabled(false)
        .build(app)?;
    let mut items: Vec<Box<dyn IsMenuItem<Wry>>> = vec![Box::new(caption)];
    for layer in app.state::<AppState>().preview.layers() {
        items.push(Box::new(check_item(app, &layer)?));
    }
    Ok(items)
}

/// Shows the preview's sources in the Preview menu: the same sources only change their checks, others replace them.
/// On the main thread, one update after the other, with no lock held (as `lists::show`).
pub fn show_preview_sources(app: &AppHandle) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Err(e) = update_sources(&handle) {
            log::warn!("Couldn't update the Preview menu: {e}");
        }
    });
    if let Err(e) = queued {
        log::warn!("Couldn't queue the Preview menu's update: {e}");
    }
}

fn update_sources(app: &AppHandle) -> tauri::Result<()> {
    let Some(MenuItemKind::Submenu(submenu)) = app.menu().and_then(|menu| menu.get(SUBMENU_ID))
    else {
        return Ok(());
    };
    let layers = app.state::<AppState>().preview.layers();
    let shown = shown_sources(&submenu)?;
    if matches_layers(&shown, &layers) {
        for (item, layer) in shown.iter().zip(&layers) {
            item.set_checked(layer.on)?;
        }
        return Ok(());
    }
    for item in &shown {
        submenu.remove(item)?;
    }
    for (index, layer) in layers.iter().enumerate() {
        submenu.insert(&check_item(app, layer)?, index + 1)?;
    }
    Ok(())
}

/// The "Include <source>" items the Preview menu shows now.
fn shown_sources(submenu: &Submenu<Wry>) -> tauri::Result<Vec<CheckMenuItem<Wry>>> {
    Ok(submenu
        .items()?
        .into_iter()
        .filter_map(|item| match item {
            MenuItemKind::Check(check) if check.id().as_ref().starts_with(INCLUDE_PREFIX) => {
                Some(check)
            }
            _ => None,
        })
        .collect())
}

/// The shown items are the layers' sources, in order, so only their checks need to follow.
fn matches_layers(shown: &[CheckMenuItem<Wry>], layers: &[PreviewLayer]) -> bool {
    shown.len() == layers.len()
        && shown
            .iter()
            .zip(layers)
            .all(|(item, layer)| item.id().as_ref() == command(layer))
}

/// `listed` with the preview's sources where the Preview menu has them: before its own items, or before the next
/// menu's when none of them is listed.
pub fn with_preview_sources(
    mut listed: Vec<MenuCommand>,
    layers: &[PreviewLayer],
) -> Vec<MenuCommand> {
    let after: Vec<&str> = MENUS
        .iter()
        .map(|(title, _)| *title)
        .skip_while(|title| *title != PREVIEW_MENU.0)
        .collect();
    let at = listed
        .iter()
        .position(|item| after.contains(&item.menu.as_str()))
        .unwrap_or(listed.len());
    let sources = layers.iter().map(|layer| MenuCommand {
        menu: PREVIEW_MENU.0.to_string(),
        label: label(layer),
        command: command(layer),
        key: None,
        checked: Some(layer.on),
    });
    listed.splice(at..at, sources);
    listed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::Icon;

    fn layer(key: &str, label: &str, on: bool) -> PreviewLayer {
        PreviewLayer {
            key: key.into(),
            label: label.into(),
            icon: Icon::User,
            amount: "0".into(),
            on,
            turned_off: false,
            switched: !on,
            hint: String::new(),
        }
    }

    fn entry(menu: &str, command: &str) -> MenuCommand {
        MenuCommand {
            menu: menu.into(),
            label: command.into(),
            command: command.into(),
            key: None,
            checked: None,
        }
    }

    fn commands(listed: &[MenuCommand]) -> Vec<&str> {
        listed.iter().map(|item| item.command.as_str()).collect()
    }

    fn layers() -> Vec<PreviewLayer> {
        vec![
            layer("user", "User", true),
            layer("plugin:review-kit@example-tools", "review-kit", false),
        ]
    }

    #[test]
    fn sources_become_checked_include_items_in_the_preview_menu() {
        let listed = with_preview_sources(Vec::new(), &layers());

        assert_eq!(
            listed,
            vec![
                MenuCommand {
                    menu: "Preview".into(),
                    label: "Include User".into(),
                    command: "preview:include:user".into(),
                    key: None,
                    checked: Some(true),
                },
                MenuCommand {
                    menu: "Preview".into(),
                    label: "Include review-kit".into(),
                    command: "preview:include:plugin:review-kit@example-tools".into(),
                    key: None,
                    checked: Some(false),
                },
            ]
        );
    }

    #[test]
    fn sources_come_before_reset_preview() {
        let listed = vec![
            entry("List", "page:list.sortByCost"),
            entry("Preview", "preview:reset"),
            entry("Item", "page:item.edit"),
        ];

        let found = with_preview_sources(listed, &layers());

        assert_eq!(
            commands(&found),
            [
                "page:list.sortByCost",
                "preview:include:user",
                "preview:include:plugin:review-kit@example-tools",
                "preview:reset",
                "page:item.edit",
            ]
        );
    }

    #[test]
    fn without_reset_preview_sources_come_before_the_item_menu() {
        let listed = vec![
            entry("List", "page:list.sortByCost"),
            entry("Item", "page:item.edit"),
            entry("Help", "app:logs"),
        ];

        let found = with_preview_sources(listed, &layers());

        assert_eq!(
            commands(&found),
            [
                "page:list.sortByCost",
                "preview:include:user",
                "preview:include:plugin:review-kit@example-tools",
                "page:item.edit",
                "app:logs",
            ]
        );
    }

    #[test]
    fn with_no_later_menu_listed_sources_go_at_the_end() {
        let listed = vec![
            entry("File", "project:open"),
            entry("List", "page:list.sortByCost"),
        ];

        let found = with_preview_sources(listed, &layers());

        assert_eq!(
            commands(&found),
            [
                "project:open",
                "page:list.sortByCost",
                "preview:include:user",
                "preview:include:plugin:review-kit@example-tools",
            ]
        );
    }

    #[test]
    fn no_layers_leave_the_listing_as_it_is() {
        let listed = vec![
            entry("List", "page:list.sortByCost"),
            entry("Preview", "preview:reset"),
        ];

        assert_eq!(with_preview_sources(listed.clone(), &[]), listed);
    }
}
