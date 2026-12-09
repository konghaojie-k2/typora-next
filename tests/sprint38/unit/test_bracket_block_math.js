#!/usr/bin/env node
// -*- coding: utf-8 -*-
/**
 * 块级 \[ ... \]（整行锚定）单元测试 — Sprint 38
 *
 * 覆盖聊天气泡链路（markdown-utils.js）与真实 vendored KaTeX 可渲染性。
 * Rust 提取层的同构规则由
 * crates/docx-export/tests/bracket_block_math_test.rs 覆盖。
 *
 * Run: node tests/sprint38/unit/test_bracket_block_math.js
 */

const TestRunner = require('../../shared/test-runner');
const path = require('path');

// DOM/window mock 必须在 require 之前（escapeHtml 用 document，IIFE 挂 window）
global.window = global.window || {};
global.document = {
  createElement: () => {
    const el = {};
    let html = '';
    Object.defineProperty(el, 'textContent', {
      set(v) {
        html = String(v).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
      }
    });
    Object.defineProperty(el, 'innerHTML', { get: () => html });
    return el;
  }
};

const { markdownToHtml } = require('../../../dist/scripts/markdown-utils');
const realKatex = require(path.join(__dirname, '../../../dist/vendor/katex/katex.min.js'));

let katexCalls = [];
function installFakeKatex() {
  katexCalls = [];
  global.katex = {
    renderToString(tex, opts) {
      katexCalls.push({ tex, displayMode: !!(opts && opts.displayMode) });
      const display = opts && opts.displayMode ? 1 : 0;
      return `<span data-katex="${encodeURIComponent(tex)}" data-display="${display}"></span>`;
    }
  };
}
function removeKatex() {
  delete global.katex;
  delete global.window.katex;
  katexCalls = [];
}

// ============================================
// 绿区：整行块级必须渲染
// ============================================

TestRunner.test('整行 \\[ ... \\] 走 katex 且 displayMode 为 true', () => {
  installFakeKatex();
  const tex = 'T=T(\\text{wafer ID},r,t_\\mathrm{birth},\\text{material age})';
  const html = markdownToHtml('\\[ ' + tex + ' \\]');
  const call = katexCalls.find(c => c.tex === tex);
  TestRunner.assert(!!call, `katex 未收到原始 tex: ${JSON.stringify(katexCalls)}`);
  TestRunner.assert(call.displayMode === true, '块级公式必须 displayMode true');
  TestRunner.assert(html.includes(encodeURIComponent(tex)), `渲染结果缺失: ${html}`);
});

TestRunner.test('多行块级（无空行）走 katex', () => {
  installFakeKatex();
  markdownToHtml('\\[\n  a = b \\\\\n  c = d\n\\]');
  const call = katexCalls.find(c => c.tex.includes('a = b') && c.tex.includes('c = d'));
  TestRunner.assert(!!call, `多行块级未命中: ${JSON.stringify(katexCalls)}`);
  TestRunner.assert(call.displayMode === true, '多行块级必须 displayMode true');
});

TestRunner.test('行首缩进的块级仍命中', () => {
  installFakeKatex();
  markdownToHtml('  \\[ x = 1 \\]');
  TestRunner.assert(katexCalls.some(c => c.tex === 'x = 1'), `未命中: ${JSON.stringify(katexCalls)}`);
});

// ============================================
// 红区：转义方括号绝不能被吞
// ============================================

const NO_MATH_CASES = [
  ['句中引用标记', '参考文献 \\[1\\] 指出……'],
  ['数组下标', '数组写成 a\\[0\\] 与 b\\[1\\]'],
  ['转义链接', '转义链接：\\[不是链接\\](http://x)'],
  ['开定界符不在行首', '前文 \\[ x = 1 \\]'],
  ['闭定界符不在行尾', '\\[ x = 1 \\] 后文'],
  ['内容跨空行', '\\[ a = b\n\nc = d \\]'],
  ['开定界符前有反斜杠', '\\\\[ x = 1 \\]'],
  ['闭定界符前有反斜杠', '\\[ x = 1 \\\\]'],
  ['空块', '\\[\\]'],
];

for (const [name, src] of NO_MATH_CASES) {
  TestRunner.test(`不误伤：${name}`, () => {
    installFakeKatex();
    markdownToHtml(src);
    TestRunner.assert(katexCalls.length === 0, `不应触发 katex: ${JSON.stringify(katexCalls)}`);
  });
}

TestRunner.test('代码围栏内的 \\[ \\] 不算公式', () => {
  installFakeKatex();
  const html = markdownToHtml('示例：\n```latex\n\\[ x = 1 \\]\n```\n完毕');
  TestRunner.assert(katexCalls.length === 0, `围栏内不应触发 katex: ${JSON.stringify(katexCalls)}`);
  TestRunner.assert(html.includes('<pre><code>'), `围栏应仍是代码块: ${html}`);
});

// ============================================
// 不回归：$ / $$ 语义不变
// ============================================

TestRunner.test('$$ 与 $ 仍按原语义渲染', () => {
  installFakeKatex();
  markdownToHtml('$$x=1$$ 与 $y=2$');
  TestRunner.assert(katexCalls.some(c => c.tex === 'x=1' && c.displayMode === true), '$$ 应为 display');
  TestRunner.assert(katexCalls.some(c => c.tex === 'y=2' && c.displayMode === false), '$ 应为 inline');
});

TestRunner.test('$$ 内部的 \\[ \\] 不重复提取', () => {
  installFakeKatex();
  markdownToHtml('$$\\n\\[\nx = 1\n\\]\n$$');
  TestRunner.assert(katexCalls.length === 1, `应只提取一次: ${JSON.stringify(katexCalls)}`);
  TestRunner.assert(katexCalls[0].tex.includes('\\['), '内层定界符应留在 $$ 内容里');
});

// ============================================
// 真实 KaTeX 验收 + 无 katex 回退
// ============================================

TestRunner.test('真实 KaTeX 可渲染用户那条公式', () => {
  removeKatex();
  global.katex = realKatex;
  const tex = 'T=T(\\text{wafer ID},r,t_\\mathrm{birth},\\text{material age})';
  const html = markdownToHtml('\\[ ' + tex + ' \\]');
  TestRunner.assert(html.includes('katex'), `真实 KaTeX 输出缺失: ${html.slice(0, 200)}`);
  TestRunner.assert(!html.includes('\\['), `定界符不应残留: ${html.slice(0, 200)}`);
});

TestRunner.test('无 katex 时块级公式回退原文', () => {
  removeKatex();
  const html = markdownToHtml('\\[ x = 1 \\]');
  TestRunner.assert(html.includes('x = 1'), `回退应保留源码: ${html}`);
});

removeKatex();
TestRunner.run().then(({ failed }) => {
  if (failed > 0) process.exit(1);
});
