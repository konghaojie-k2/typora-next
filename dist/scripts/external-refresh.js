/**
 * External Refresh — 切回标签时的外部修改检测决策
 *
 * 背景：watcher 是单文件、随焦点切换的（main.js watchCurrentFile）。
 * 后台标签的文件被外部修改时既无监听也无提示，切回后渲染的仍是
 * 打开时缓存的 tab.content。本模块回答一个问题：重读磁盘后，
 * 要不要弹"已在外部修改"提示。
 *
 * 纯函数、无副作用；main.js 负责 IO（open_file）与时序（竞态保护）。
 */
(function (root, factory) {
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = factory();
  } else {
    root.ExternalRefresh = factory();
  }
})(typeof window !== 'undefined' ? window : globalThis, function () {
  /**
   * 是否应弹"已在外部修改"刷新提示。
   *
   * @param {string} cachedContent 标签打开时缓存的内容（tab.content）
   * @param {string|undefined|null} diskContent 重读磁盘得到的内容；读取失败传非字符串
   * @param {boolean} promptVisible 当前是否已有刷新提示在屏
   * @returns {boolean}
   *
   * 规则：
   * - 已有提示在屏 → 不重复弹
   * - 磁盘读取失败（非字符串）→ 被动检测永不误报
   * - 缓存缺失但磁盘内容有效 → 保守提示
   * - 磁盘与缓存不一致 → 提示
   */
  function shouldPromptExternalRefresh(cachedContent, diskContent, promptVisible) {
    if (promptVisible) return false;
    if (typeof diskContent !== 'string') return false;
    if (typeof cachedContent !== 'string') return true;
    return diskContent !== cachedContent;
  }

  /**
   * watcher 的 file-changed 事件是否值得去重读磁盘校验。
   *
   * macOS FSEvents 的事件不能当作"内容变了"的证据：
   * - 每次打开/切标签都会重建监听流，新流会重放最近的写入事件
   * - 一次写入会连发多条 Modify（Create / Metadata / xattr / Data）
   * - 仅 xattr 或元数据变化也会被报成 Modify(Data(Content))
   *
   * 因此事件只当触发器：先合并，再重读磁盘与 tab.content 比对，
   * 由 shouldPromptExternalRefresh 决定是否提示。
   *
   * @param {{isActiveTab?: boolean, selfWriteInFlight?: number, promptVisible?: boolean}} [options]
   * @returns {boolean}
   */
  function shouldVerifyFileChange(options) {
    const opts = options || {};
    // 本应用自己正在写盘：这些事件来自自己的写入，不是外部修改
    if (opts.selfWriteInFlight > 0) return false;
    // 已有提示在屏：不重复读盘
    if (opts.promptVisible) return false;
    // 事件不属于当前标签：watcher 只跟随当前标签，忽略其余
    if (!opts.isActiveTab) return false;
    return true;
  }

  return { shouldPromptExternalRefresh, shouldVerifyFileChange };
});
