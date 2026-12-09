//! TDD tests for block-level \[ ... \] math (line-anchored) — Sprint 38.
//!
//! Background: \[ and \] are legal Markdown escapes for literal brackets.
//! pulldown-cmark strips the backslashes, so KaTeX auto-render never sees a
//! delimiter and the formula shows up as plain text.
//!
//! The extractor gains block-level \[ ... \], but only when it owns its
//! lines: opener at line start, closer at line end, no blank line inside,
//! never inside a code block. Otherwise citation markers \[1\], array
//! subscripts a\[0\] and escaped links \[text\](url) get swallowed as math.
//!
//! Inline \( ... \) is explicitly out of scope.

use docx_export::{extract_math_blocks, MathBlock};

fn all_blocks(text: &str) -> Vec<MathBlock> {
    extract_math_blocks(text).into_iter().map(|(_, _, b)| b).collect()
}

fn block_tex(text: &str) -> Vec<String> {
    all_blocks(text)
        .into_iter()
        .filter_map(|b| match b {
            MathBlock::Block(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn assert_no_math(text: &str) {
    let found = all_blocks(text);
    assert!(
        found.is_empty(),
        "expected no math, got {:?} from {:?}",
        found,
        text
    );
}

// ---------- 绿区：整行块级必须被识别 ----------

#[test]
fn line_anchored_bracket_block_is_extracted() {
    let text = r"\[ T=T(\text{wafer ID},r,t_\mathrm{birth},\text{material age}) \]";
    let blocks = block_tex(text);
    assert_eq!(blocks.len(), 1, "got: {:?}", blocks);
    assert_eq!(
        blocks[0],
        r"T=T(\text{wafer ID},r,t_\mathrm{birth},\text{material age})"
    );
}

#[test]
fn leading_spaces_before_opener_are_allowed() {
    let text = "  \\[ x = 1 \\]";
    assert_eq!(block_tex(text), vec!["x = 1".to_string()]);
}

#[test]
fn multiline_bracket_block_without_blank_line_is_extracted() {
    let text = "\\[\n  a = b \\\\\n  c = d\n\\]";
    let blocks = block_tex(text);
    assert_eq!(blocks.len(), 1, "got: {:?}", blocks);
    assert!(blocks[0].contains("a = b"), "got: {}", blocks[0]);
    assert!(blocks[0].contains("c = d"), "got: {}", blocks[0]);
    assert!(
        !blocks[0].contains(r"\["),
        "定界符不应留在内容里: {}",
        blocks[0]
    );
}

#[test]
fn bracket_block_content_goes_through_sanitize() {
    let text = r"\[ 1800\sim2000\,^\circ \]";
    let blocks = block_tex(text);
    assert_eq!(blocks.len(), 1, "got: {:?}", blocks);
    assert!(blocks[0].contains(r"\,{}^\circ"), "got: {}", blocks[0]);
}

#[test]
fn multiple_bracket_blocks_are_all_extracted() {
    let text = "\\[ x = 1 \\]\n\n中间正文\n\n\\[ y = 2 \\]";
    assert_eq!(
        block_tex(text),
        vec!["x = 1".to_string(), "y = 2".to_string()]
    );
}

#[test]
fn bracket_block_range_maps_back_to_source() {
    let text = "前\n\n\\[ x = 1 \\]\n\n后";
    let found = extract_math_blocks(text);
    assert_eq!(found.len(), 1, "got: {:?}", found);
    let (start, end, _) = found[0];
    let slice: String = text.chars().skip(start).take(end - start).collect();
    assert_eq!(slice, r"\[ x = 1 \]");
}

// ---------- 红区：转义方括号绝不能被吞 ----------

#[test]
fn mid_sentence_citation_is_not_math() {
    assert_no_math(r"参考文献 \[1\] 指出……");
}

#[test]
fn array_subscripts_are_not_math() {
    assert_no_math(r"数组写成 a\[0\] 与 b\[1\]");
}

#[test]
fn escaped_link_is_not_math() {
    assert_no_math(r"转义链接：\[不是链接\](http://x)");
}

#[test]
fn inline_code_bracket_is_not_math() {
    assert_no_math("正则示例 \u{60}a\\[0\\]\u{60}（行内代码）");
}

#[test]
fn opener_must_start_the_line() {
    assert_no_math(r"前文 \[ x = 1 \]");
}

#[test]
fn closer_must_end_the_line() {
    assert_no_math(r"\[ x = 1 \] 后文");
}

#[test]
fn content_must_not_cross_a_blank_line() {
    assert_no_math("\\[ a = b\n\nc = d \\]");
}

#[test]
fn escaped_backslash_before_opener_is_not_math() {
    assert_no_math(r"\\[ x = 1 \]");
}

#[test]
fn escaped_backslash_before_closer_is_not_math() {
    assert_no_math(r"\[ x = 1 \\]");
}

#[test]
fn empty_bracket_block_is_not_math() {
    assert_no_math(r"\[\]");
    assert_no_math(r"\[   \]");
}

// ---------- 代码围栏：讲 LaTeX 语法的示例不能被吃 ----------

#[test]
fn fenced_code_block_bracket_is_not_math() {
    assert_no_math("\u{60}\u{60}\u{60}latex\n\\[ x = 1 \\]\n\u{60}\u{60}\u{60}");
}

#[test]
fn indented_code_block_bracket_is_not_math() {
    assert_no_math("    \\[ x = 1 \\]");
}

// ---------- 不回归：$ / $$ 语义不变 ----------

#[test]
fn dollar_math_is_unaffected() {
    let text = "$$x=1$$ 与 $y=2$";
    let found = all_blocks(text);
    assert_eq!(found.len(), 2, "got: {:?}", found);
    assert_eq!(found[0], MathBlock::Block("x=1".to_string()));
    assert_eq!(found[1], MathBlock::Inline("y=2".to_string()));
}

#[test]
fn dollar_block_wins_over_bracket_inside_it() {
    let text = "$$\n\\[\nx = 1\n\\]\n$$";
    let blocks = block_tex(text);
    assert_eq!(blocks.len(), 1, "got: {:?}", blocks);
    assert!(
        blocks[0].contains(r"\["),
        "内层定界符应留在 $$ 内容里: {}",
        blocks[0]
    );
}

#[test]
fn bracket_block_followed_by_citation_only_extracts_the_block() {
    let text = "\\[ x = 1 \\]\n\n正文 \\[1\\] 引用";
    assert_eq!(block_tex(text), vec!["x = 1".to_string()]);
}
