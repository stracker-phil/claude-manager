//! Building the menu bar from the items: only known commands, enabled as the bus says, keys with the owner's
//! overrides, and macOS's standard items around them.

use tauri::menu::{AboutMetadata, IsMenuItem, Menu, MenuItemBuilder, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Manager, Wry};

use super::items::{
    APP_MENU, EDIT_MENU, Item, MENUS, MenuDef, PREVIEW_MENU, VIEW_MENU, WINDOW_MENU,
};
use super::keys::effective_accelerator;
use super::lists::{self, LISTS};
use super::preview::{SUBMENU_ID, source_items};
use super::{MenuKeys, shown_groups};
use crate::bus::{self, CommandStatus};
use crate::state::AppState;
use crate::store::settings::Shortcuts;

struct Ctx<'a> {
    app: &'a AppHandle,
    commands: &'a dyn CommandStatus,
    /// `None` while Settings → Shortcuts records a key, so the menu doesn't take it.
    shortcuts: Option<&'a Shortcuts>,
}

impl Ctx<'_> {
    fn accelerator(&self, item: &Item) -> Option<String> {
        self.shortcuts
            .and_then(|shortcuts| effective_accelerator(item, shortcuts))
    }
}

type Builder<'a> = SubmenuBuilder<'a, Wry, AppHandle>;

fn with_items<'a>(
    ctx: &Ctx<'a>,
    mut builder: Builder<'a>,
    items: &[&Item],
) -> tauri::Result<Builder<'a>> {
    for item in items {
        let menu_item = || {
            MenuItemBuilder::with_id(item.command, item.label)
                .enabled(ctx.commands.is_enabled(item.command))
        };
        let built = match ctx.accelerator(item) {
            Some(accelerator) => menu_item()
                .accelerator(&accelerator)
                .build(ctx.app)
                .or_else(|e| {
                    log::warn!("Menu item {} can't take {accelerator}: {e}", item.command);
                    menu_item().build(ctx.app)
                })?,
            None => menu_item().build(ctx.app)?,
        };
        builder = builder.item(&built);
        builder = with_lists_after(ctx, builder, item.command)?;
    }
    Ok(builder)
}

/// The submenus of the lists that follow the item of `command` (`menu::lists`).
fn with_lists_after<'a>(
    ctx: &Ctx<'a>,
    mut builder: Builder<'a>,
    command: &str,
) -> tauri::Result<Builder<'a>> {
    for list in LISTS.iter().filter(|list| list.after == command) {
        if list.separated {
            builder = builder.separator();
        }
        builder = builder.item(&lists::submenu(ctx.app, list)?);
    }
    Ok(builder)
}

/// The shown groups with a separator between each two.
fn with_groups<'a>(
    ctx: &Ctx<'a>,
    mut builder: Builder<'a>,
    groups: &'static [&'static [Item]],
) -> tauri::Result<Builder<'a>> {
    for (i, items) in shown_groups(groups, ctx.commands).iter().enumerate() {
        if i > 0 {
            builder = builder.separator();
        }
        builder = with_items(ctx, builder, items)?;
    }
    Ok(builder)
}

fn app_submenu(ctx: &Ctx) -> tauri::Result<Submenu<Wry>> {
    let builder = SubmenuBuilder::new(ctx.app, APP_MENU.0)
        .about(Some(AboutMetadata::default()))
        .separator();
    // Settings above Services, Quit below Hide.
    let (above, below) = APP_MENU.1.split_at(1);
    let builder = with_groups(ctx, builder, above)?
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator();
    with_groups(ctx, builder, below)?.build()
}

/// A menu with its own items and macOS's standard items around them; Edit and Window hold standard items only.
fn submenu(ctx: &Ctx, (title, groups): MenuDef) -> tauri::Result<Submenu<Wry>> {
    if title == APP_MENU.0 {
        return app_submenu(ctx);
    }
    let builder = SubmenuBuilder::new(ctx.app, title);
    if title == EDIT_MENU.0 {
        return builder
            .undo()
            .redo()
            .separator()
            .cut()
            .copy()
            .paste()
            .select_all()
            .build();
    }
    if title == WINDOW_MENU.0 {
        return builder
            .minimize()
            .maximize()
            .separator()
            .bring_all_to_front()
            .build();
    }
    if title == PREVIEW_MENU.0 {
        return preview_submenu(ctx);
    }
    let builder = with_groups(ctx, builder, groups)?;
    if title == VIEW_MENU.0 {
        return builder.separator().fullscreen().build();
    }
    builder.build()
}

/// The session preview's sources, then Reset Preview; found again by its id to follow the preview.
fn preview_submenu(ctx: &Ctx) -> tauri::Result<Submenu<Wry>> {
    let mut builder = SubmenuBuilder::with_id(ctx.app, SUBMENU_ID, PREVIEW_MENU.0);
    for item in source_items(ctx.app)? {
        builder = builder.item(item.as_ref());
    }
    with_groups(ctx, builder.separator(), PREVIEW_MENU.1)?.build()
}

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let registry = app.state::<bus::Commands>();
    let commands = registry.available(app);
    let shortcuts = app.state::<AppState>().settings.get().shortcuts;
    let ctx = Ctx {
        app,
        commands: &commands,
        shortcuts: (!app.state::<MenuKeys>().paused()).then_some(&shortcuts),
    };
    let menus = MENUS
        .iter()
        .map(|menu| submenu(&ctx, *menu))
        .collect::<tauri::Result<Vec<_>>>()?;
    let items: Vec<&dyn IsMenuItem<Wry>> = menus.iter().map(|menu| menu as _).collect();
    Menu::with_items(app, &items)
}
