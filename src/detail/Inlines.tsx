import { Image } from "lucide-react";
import { api, type Inline } from "../api";
import { attempt } from "../state/attempt";

/** Inline Markdown from Rust's block tree (ADR 0018): https links open in the browser, other links show their
 *  target, images show their alt text and path and are never loaded. */
export function Inlines({ content }: { content: Inline[] }) {
  return content.map((inline, index) => <InlineView key={index} inline={inline} />);
}

function InlineView({ inline }: { inline: Inline }) {
  switch (inline.kind) {
    case "text":
      return inline.text;
    case "code":
      return <code className="md-inline-code">{inline.text}</code>;
    case "emphasis":
      return (
        <em>
          <Inlines content={inline.content} />
        </em>
      );
    case "strong":
      return (
        <strong>
          <Inlines content={inline.content} />
        </strong>
      );
    case "strike":
      return (
        <s>
          <Inlines content={inline.content} />
        </s>
      );
    case "link":
      return inline.external ? (
        <a
          className="md-link"
          href={inline.href}
          title={inline.href}
          onClick={(e) => {
            e.preventDefault();
            void attempt(api.openUrl(inline.href), "Could not open the link");
          }}
        >
          <Inlines content={inline.content} />
        </a>
      ) : (
        <span className="md-link md-link--local" title={inline.href}>
          <Inlines content={inline.content} />
        </span>
      );
    case "image":
      return (
        <span className="md-image" title={inline.src}>
          <Image size={13} aria-hidden />
          {inline.alt || "Image"}
          <code className="md-image__path">{inline.src}</code>
        </span>
      );
    case "break":
      return <br />;
  }
}
