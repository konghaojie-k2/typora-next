#!/usr/bin/env node
// -*- coding: utf-8 -*-
/**
 * BDD Acceptance Steps for 块级 \[ ... \] 兼容（Sprint 38）
 *
 * 仿 sprint25 模式：直接读真实源码断言接线存在，缺失即 throw。
 *
 * 行为层（整行锚定 / 误伤防护 / 不回归）由：
 * - cargo test --test bracket_block_math_test（crates/docx-export）
 * - node tests/sprint38/unit/test_bracket_block_math.js（气泡链路 + 真实 KaTeX）
 * 覆盖。
 */

const fs = require('fs');
const path = require('path');
const { StepRegistry } = require('../shared/runner');

const steps = new StepRegistry();

const CRATE_SRC = path.join(__dirname, '../../src-tauri/crates/docx-export/src/lib.rs');
const CRATE_TESTS = path.join(__dirname, '../../src-tauri/crates/docx-export/tests');
const CHAT_RENDERER = path.join(__dirname, '../../dist/scripts/markdown-utils.js');
const JS_TEST = path.join(__dirname, '../sprint38/unit/test_bracket_block_math.js');

function read(p) {
  if (!fs.existsSync(p)) {
    throw new Error(`source file missing on disk: ${p}`);
  }
  return fs.readFileSync(p, 'utf-8');
}

function mustInclude(haystack, needle, what) {
  if (!haystack.includes(needle)) {
    throw new Error(`missing expected content: ${what} (${JSON.stringify(needle.slice(0, 60))})`);
  }
}

// ============================================
// Given
// ============================================

steps.given('the real docx-export crate source', function () {
  this.crateSrc = read(CRATE_SRC);
  this.extractFn = this.crateSrc.split('pub fn extract_math_blocks')[1] || '';
});

// ============================================
// Then — 提取层接线
// ============================================

steps.then('extract_math_blocks should recognize line-anchored bracket block math', function () {
  mustInclude(this.crateSrc, 'fn scan_bracket_block', 'scan_bracket_block 辅助函数');
  mustInclude(this.extractFn, 'scan_bracket_block', 'extract_math_blocks 调用块级扫描');
  mustInclude(this.extractFn, 'MathBlock::Block', '块级公式出口');
});

steps.then('the bracket block rule should require line anchoring', function () {
  mustInclude(this.crateSrc, 'fn is_line_start', '行首判定函数');
  mustInclude(this.extractFn, 'is_line_start', '开定界符必须行首');
  mustInclude(this.crateSrc, 'at_line_end', '闭定界符必须行尾');
  mustInclude(this.crateSrc, 'blank_line', '内容不得跨空行');
});

steps.then('the bracket block rule should skip code blocks', function () {
  mustInclude(this.extractFn, 'find_code_block_ranges', '块级 \\[ \\] 需跳过代码围栏');
});

// ============================================
// Then — 测试资产与气泡链路
// ============================================

steps.then('the rust bracket math test file should exist', function () {
  const p = path.join(CRATE_TESTS, 'bracket_block_math_test.rs');
  if (!fs.existsSync(p)) {
    throw new Error(`rust test file missing: ${p}`);
  }
});

steps.then('the JS bracket math test file should exist', function () {
  if (!fs.existsSync(JS_TEST)) {
    throw new Error(`JS test missing: ${JS_TEST}`);
  }
});

steps.then('the chat bubble renderer should share the bracket block rule', function () {
  const src = read(CHAT_RENDERER);
  mustInclude(src, 'CHATMATH_', '气泡数学占位符');
  mustInclude(src, '\\\\\\[', '气泡链路块级 \\[ \\] 规则');
});

module.exports = steps;
