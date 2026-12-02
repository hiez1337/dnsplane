import React from "react";

interface ReleaseNotesProps {
  markdown?: string | null;
  emptyText?: string;
}

type Block =
  | { kind: "heading"; text: string }
  | { kind: "list"; items: string[] }
  | { kind: "paragraph"; text: string };

const INLINE_TOKEN_RE = /(`[^`]+`|\*\*[^*]+\*\*|\[([^\]]+)\]\(https?:\/\/[^)]+\))/g;
const VERSION_ONLY_HEADING_RE = /^\[?v?\d+\.\d+\.\d+\]?(\s*[—-].*)?$/i;

function renderInline(text: string): React.ReactNode[] {
  const nodes: React.ReactNode[] = [];
  let lastIdx = 0;
  let match: RegExpExecArray | null;
  INLINE_TOKEN_RE.lastIndex = 0;

  while ((match = INLINE_TOKEN_RE.exec(text)) !== null) {
    if (match.index > lastIdx) {
      nodes.push(text.slice(lastIdx, match.index));
    }
    const token = match[0];
    const key = `${match.index}-${token.length}`;
    if (token.startsWith("`") && token.endsWith("`")) {
      nodes.push(
        <code
          key={key}
          className="mono px-1 py-0.5 text-[11px] rounded-[4px]"
          style={{
            backgroundColor: "var(--surface-elevated)",
            border: "1px solid var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (token.startsWith("**") && token.endsWith("**")) {
      nodes.push(
        <strong key={key} className="font-semibold" style={{ color: "var(--text-primary)" }}>
          {token.slice(2, -2)}
        </strong>
      );
    } else if (match[2]) {
      nodes.push(
        <span key={key} style={{ color: "var(--text-primary)" }}>
          {match[2]}
        </span>
      );
    } else {
      nodes.push(token);
    }
    lastIdx = INLINE_TOKEN_RE.lastIndex;
  }

  if (lastIdx < text.length) {
    nodes.push(text.slice(lastIdx));
  }
  return nodes;
}

function parseBlocks(markdown: string): Block[] {
  const lines = markdown.replace(/\r\n/g, "\n").split("\n");
  const blocks: Block[] = [];
  let listItems: string[] = [];
  let paragraphLines: string[] = [];

  const flushList = () => {
    if (listItems.length > 0) {
      blocks.push({ kind: "list", items: listItems });
      listItems = [];
    }
  };

  const flushParagraph = () => {
    if (paragraphLines.length > 0) {
      blocks.push({ kind: "paragraph", text: paragraphLines.join(" ") });
      paragraphLines = [];
    }
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed === "---") {
      flushList();
      flushParagraph();
      continue;
    }
    if (trimmed.startsWith("**Full Changelog**:") || trimmed.startsWith("Full Changelog:")) {
      continue;
    }

    const headingMatch = trimmed.match(/^#{1,4}\s+(.+)$/);
    if (headingMatch) {
      flushList();
      flushParagraph();
      const title = headingMatch[1].trim();
      if (!VERSION_ONLY_HEADING_RE.test(title)) {
        blocks.push({ kind: "heading", text: title });
      }
      continue;
    }

    const bulletMatch = trimmed.match(/^[-*]\s+(.+)$/);
    if (bulletMatch) {
      flushParagraph();
      listItems.push(bulletMatch[1].trim());
      continue;
    }

    flushList();
    paragraphLines.push(trimmed);
  }

  flushList();
  flushParagraph();
  return blocks;
}

export const ReleaseNotes: React.FC<ReleaseNotesProps> = ({ markdown, emptyText }) => {
  const trimmed = markdown?.trim() ?? "";
  if (!trimmed) {
    return emptyText ? (
      <p className="text-[12px] m-0" style={{ color: "var(--text-muted)" }}>
        {emptyText}
      </p>
    ) : null;
  }

  const blocks = parseBlocks(trimmed);
  if (blocks.length === 0) {
    return null;
  }

  return (
    <div
      className="max-h-56 overflow-y-auto pr-1.5 scroller space-y-2.5 text-[12px] leading-relaxed selectable"
      style={{ color: "var(--text-secondary)" }}
    >
      {blocks.map((block, idx) => {
        if (block.kind === "heading") {
          return (
            <h4
              key={`h-${idx}`}
              className="text-[11px] font-semibold uppercase tracking-wider m-0 pt-1 first:pt-0"
              style={{ color: "var(--text-muted)" }}
            >
              {renderInline(block.text)}
            </h4>
          );
        }
        if (block.kind === "list") {
          return (
            <ul key={`l-${idx}`} className="list-none p-0 m-0 space-y-1.5">
              {block.items.map((item, itemIdx) => (
                <li key={`li-${idx}-${itemIdx}`} className="flex items-start gap-2">
                  <span
                    aria-hidden="true"
                    className="mt-[7px] w-1 h-1 rounded-full shrink-0"
                    style={{ backgroundColor: "var(--text-muted)" }}
                  />
                  <span className="min-w-0 flex-1">{renderInline(item)}</span>
                </li>
              ))}
            </ul>
          );
        }
        return (
          <p key={`p-${idx}`} className="m-0">
            {renderInline(block.text)}
          </p>
        );
      })}
    </div>
  );
};
