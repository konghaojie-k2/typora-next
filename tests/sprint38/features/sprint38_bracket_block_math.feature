Feature: 块级 \[ ... \] 公式兼容（整行锚定）

  As a learner reading LaTeX-style notes
  I want display math written as \[ ... \] to render
  So that 真 LaTeX 习惯的块级公式不再被 Markdown 转义吃成纯文本

  背景：pulldown-cmark 把 \[ \] 当作标点转义还原成 [ ]，而数学提取层
  只认 $ / $$，于是 \[ ... \] 落到页面上就是纯文本。本 sprint 只加
  块级 \[ \]，且必须整行锚定：开定界符在行首、闭定界符在行尾、内容
  不跨空行、不吃代码围栏、不误伤转义方括号（引用标记、数组下标、
  转义链接）。行内 \( \) 明确不做。

  行为层（提取规则正确性 / 误伤防护 / 不回归）由 Rust test
  （bracket_block_math_test）覆盖；聊天气泡链路由 JS unit
  （test_bracket_block_math）覆盖；本 feature 验收提取链路接线与
  测试资产存在。

  # PB38-1: 提取层支持块级 \[ \]

  Scenario: docx-export crate 支持整行块级 \[ \]
    Given the real docx-export crate source
    Then extract_math_blocks should recognize line-anchored bracket block math
    And the bracket block rule should require line anchoring
    And the bracket block rule should skip code blocks

  # PB38-2: 误伤防护与测试资产

  Scenario: 转义方括号不被吞成公式
    Given the real docx-export crate source
    Then the rust bracket math test file should exist
    And the JS bracket math test file should exist
    And the chat bubble renderer should share the bracket block rule
