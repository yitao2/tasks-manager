#!/usr/bin/env python3
"""检查核心项目文档的本地链接与 Markdown fenced code block。"""

from __future__ import annotations

import html
import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
DOCUMENTS = ("README.md",) + tuple(
    str(path.relative_to(ROOT))
    for path in sorted((ROOT / "docs").glob("*.md"))
)

LINK_PATTERN = re.compile(r"!?(?:\[[^\]]*\])\(([^)]*)\)")
FENCE_PATTERN = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
INLINE_CODE_PATTERN = re.compile(r"(?<!`)`+[^`]*`+")


def check_fences(path: Path, content: str) -> list[str]:
    """检查围栏代码块是否正确成对闭合。"""
    errors: list[str] = []
    active_char: str | None = None
    active_length = 0
    active_line = 0

    for line_number, line in enumerate(content.splitlines(), start=1):
        match = FENCE_PATTERN.match(line)
        if match is None:
            continue

        fence = match.group(1)
        suffix = match.group(2)
        char = fence[0]
        if active_char is None:
            active_char = char
            active_length = len(fence)
            active_line = line_number
            continue

        if char == active_char and len(fence) >= active_length and not suffix.strip():
            active_char = None
            active_length = 0
            active_line = 0

    if active_char is not None:
        errors.append(
            f"{path.relative_to(ROOT)}:{active_line}: "
            f"未闭合的 Markdown code fence（{active_char * active_length}）"
        )
    return errors


def link_destination(raw_target: str) -> str:
    """从 Markdown link target 中提取 URL/path，支持尖括号形式和 title。"""
    target = html.unescape(raw_target.strip())
    if not target:
        return ""
    if target.startswith("<"):
        closing = target.find(">")
        return target[1:closing] if closing >= 0 else target
    return target.split()[0]


def is_external_or_anchor(destination: str) -> bool:
    parsed = urlsplit(destination)
    return bool(parsed.scheme or parsed.netloc or not parsed.path)


def markdown_prose_for_links(content: str) -> str:
    """去掉 fenced/inline code，避免把示例代码里的路径当作文档链接。"""
    output: list[str] = []
    active_char: str | None = None
    active_length = 0

    for line in content.splitlines():
        match = FENCE_PATTERN.match(line)
        if active_char is None:
            if match is not None:
                fence = match.group(1)
                active_char = fence[0]
                active_length = len(fence)
                output.append("")
                continue
            output.append(INLINE_CODE_PATTERN.sub("", line))
            continue

        if (
            match is not None
            and match.group(1)[0] == active_char
            and len(match.group(1)) >= active_length
            and not match.group(2).strip()
        ):
            active_char = None
            active_length = 0
        output.append("")

    return "\\n".join(output)


def check_links(path: Path, content: str) -> tuple[list[str], int]:
    errors: list[str] = []
    checked = 0
    content = markdown_prose_for_links(content)

    for match in LINK_PATTERN.finditer(content):
        destination = link_destination(match.group(1))
        if not destination or is_external_or_anchor(destination):
            continue

        parsed = urlsplit(destination)
        if parsed.path.startswith("/"):
            # 以 / 开头的应用路由不是仓库文件链接。
            continue

        target_path = (path.parent / unquote(parsed.path)).resolve()
        checked += 1
        if not target_path.exists():
            line_number = content.count("\n", 0, match.start()) + 1
            errors.append(
                f"{path.relative_to(ROOT)}:{line_number}: "
                f"本地链接目标不存在：{parsed.path}"
            )

    return errors, checked


def main() -> int:
    all_errors: list[str] = []
    checked_links = 0
    checked_documents = 0

    for relative_path in DOCUMENTS:
        path = ROOT / relative_path
        if not path.is_file():
            all_errors.append(f"核心文档不存在：{relative_path}")
            continue

        checked_documents += 1
        content = path.read_text(encoding="utf-8")
        all_errors.extend(check_fences(path, content))
        link_errors, link_count = check_links(path, content)
        all_errors.extend(link_errors)
        checked_links += link_count

    if all_errors:
        print("文档静态检查失败：", file=sys.stderr)
        for error in all_errors:
            print(f"- {error}", file=sys.stderr)
        print(
            f"检查文档 {checked_documents}/{len(DOCUMENTS)} 份，"
            f"本地链接 {checked_links} 个，发现 {len(all_errors)} 个问题。",
            file=sys.stderr,
        )
        return 1

    print(
        f"文档静态检查通过：{checked_documents} 份核心文档，"
        f"{checked_links} 个本地 Markdown 链接，code fence 全部闭合。"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
