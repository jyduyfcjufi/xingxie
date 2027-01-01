# 星屑 · 0.5.1

基于 KernSDK ABI 2 的手环视觉小说引擎。当前目标为小米手环 11、212 × 520、固件 4.100.211。设备需先启用兼容的 Kern 内核。随包提供七个演出测试节点和原创美术，不包含完整故事。

## 下载与运行

[下载 v0.5.1 安装包和离线预览](https://github.com/jyduyfcjufi/xingxie/releases/tag/v0.5.1)

![星屑手环界面预览](docs/preview.png)

- 设备上安装 `dist/Stardust-Band11-4.100.211.rpk`。当前是调试签名版。设备信息返回 `0.0.0` 时视为版本未知，按型号、分辨率和实际视图判断。已知不匹配的固件仍会被拒绝。无法仅凭占位值确认真实固件。
- 电脑上直接打开 `dist/Stardust.html`。浏览器使用同一份 WASM 与 Kern 光栅器，存档保留在浏览器内，音频需真机耳机。静态图见 `dist/preview.png`。

## 从源码构建

需要 Node.js 22.12 以上、pnpm 和 Rust。请在同一个父目录中克隆两个仓库，保留 KernSDK 的目录名。下面的命令使用本版开发时的 SDK 提交。

```sh
gh repo clone jyduyfcjufi/xingxie
gh repo clone KernGameStudio/KernSDK
git -C KernSDK checkout 1d6a245975f9d7d4928b34047c1fb5b158d8c3de
pnpm --dir KernSDK install --frozen-lockfile --ignore-scripts
rustup target add wasm32-unknown-unknown
cd xingxie
npm run check
npm run preview
npm run build
```

最后一条需要 WAMR 2.4.6 的 wamrc，可放在 `../KernSDK/build/kern/wamrc` 或通过 `WAMRC` 指定。打包时若本目录有 `sign/private.pem` 和 `sign/certificate.pem`，工具使用项目证书。勿提交私钥。

## 安装排错：AstroBox 把快应用识别成表盘

**遇到「安装表盘」提示时，请取消安装，重新选择 0.5.1 或更高版本生成的 RPK。** 新旧包文件名可能相同，直接改外层文件名无法解决问题。

### 原因

AstroBox 的小米设备识别逻辑先检查 MWZ 表盘特征，再判断快应用。它会尝试读取包内的 `description.xml`、`manifest.xml` 和 `.bin` 文件。即使 `.bin` 藏在子目录中，也可能被当成表盘数据。星屑 0.5.0 的 `common/data/0.bin` 是索引纹理，其中一段调色板字节恰好符合表盘 ID 的匹配规则，因而在检查快应用清单前就可能被判作表盘。可对照 AstroBox-NG-Module-Core 的 `src/device/xiaomi/resutils.rs` 中的 `get_file_type` 和 `read_mwz_inner_bin`。

### 修复与防回归

- 从 0.5.1 起，剧本块、纹理和缩略图统一使用 `common/data/<编号>.xres`。数据仍按二进制读取，外层继续使用 `.rpk`，包名保持不变。
- 新增资源时，避免在包内任何目录使用 `.bin`、`description.xml` 或 `manifest.xml`。保留工具链生成的 `manifest.json` 和 `manifest-watch.json`。设备类型 `watch` 是手环快应用的正常配置。
- 修改资源路径时同步更新 `tools/compiler.mjs` 与 `src/resources.js`，然后运行 `npm run build` 重新构建和签名。直接编辑已签名的 RPK 会使签名失效。构建脚本会拦截冲突文件名，`tests/rpk.mjs` 会逐项核对包内资源与运行时读取结果。

## 操作

| 操作 | 功能 |
| --- | --- |
| 轻触正文 | 补全当前页，再点前进。连续播放中轻触停止 |
| 下滑 / 上滑 / 右滑 | 阅读菜单 / 查看并回到历史页 / 退一页 |
| 双指轻触 | 切换纯画面。长按可设为隐藏、按住快进或关闭 |
| 存档 | 自动档单独保存。12 个手动槽分四页，滑动或点翻页，长按已用槽可确认删除 |
| 流程 | 点结局看选择次数，长按设置引导。推荐项用朱红色标注，偏离后停止推荐 |
| 画廊 | 按组解锁。左右拖动或轻触两侧平移宽图，底部箭头换差分，中间轻触隐藏控件，顶部关闭 |
| 关于 | 连点标题七次进入辅助工具，可解锁画廊、标记通关或清除通关标记 |

主要页面切换复用上一帧绘制指令，转场约 192 毫秒。普通翻页、快进快退、列表翻页、差分和控件直接切换。剧本单独声明的演出仍按脚本播放。设置中选静态会关闭动效。开屏动画由 Kern 提供。

## 制作作品

编辑 `project/story.json` 和 `project/art/` 后重新构建。脚本、立绘、背景与界面代码相互独立。换作品时更换 package，删除示例的 compatible 数组，避免串档。

- images 注册项目内 PNG。scenes 定义背景、至多两位演员和特效。坐标以 212 × 520 为基准。blink 使用眼睛补丁图名和原图像素坐标。panorama 指定宽画面显示宽度，测试图使用 424。fx 支持 none、petals、rain、snow 和 stars。
- cover 使用场景的背景图，显示在封面上部。标题取 title，建议 1 至 4 个字。图标文件为 art/icon.png。tools/art.py 可重绘测试素材，需要 Pillow 和 rsvg-convert，会覆盖同名图片。
- entry 指向起始节点。每个节点填写 scene 和 text，可加 speaker。next、choices、end 三选一。长句自动按实测字宽分页，支持显式换行。transition 支持 cut、fade、wipe、flash、slide、shake，ms 指定时间。
- choices 支持 1 到 3 项，提示和选项各限 8 字。每项有 label 和 to。when 使用三元数组，例如 ["light", "==", 1]。保证至少一项无条件可选。先执行 set 再执行 add，变量使用 16 位饱和整数。vars 最多声明 8 个变量。
- chapter 标记章节起点。章节顺序取节点声明顺序，hidden 隐藏入口，afterClear 要求已通关。直接选章从初始变量开始，阅读菜单的下一章保留当前变量。end 为 true 时可用 ending 命名结局。构建时按条件与变量搜索引导路线，搜索状态上限取 12000 与节点总数八倍中的较大值。
- gallery 为组名，variants 是该节点解锁的场景名列表，省略时只解锁当前场景。重复组名合并，未访问节点的差分保留锁定。
- voice 支持项目内单声道 Ogg Opus，按 Kern 要求使用 12 kHz、CELT、20 ms、24 kb/s CBR。music 使用自备 PPQN MIDI，最大 32 KiB，设为 null 可停止。一条音轨，需已连接耳机。
- 引擎最多支持 65535 个节点，历史保留 24 页。memory 为 WASM 内存上限，以 KiB 为单位，须为 64 的倍数。示例上限 256，桌面测得初始分配 128。脚本变更会更新存档版本。仅在节点序号、变量顺序和文本位置均兼容时，将旧 build/story.rs 中的 REV 八位十六进制值加入 compatible。

## 分块加载与功耗

构建时自动拆分剧本，每块至多 96 个节点、6 KiB。手环端保留两个近期块，顺序阅读时页面可预取一个后续块。跳至下一选项的目标在构建时计算。图片和缩略图按需读取，保留原索引色数据。静态索引、分支条件、引导路线、MIDI 和最大单张纹理仍影响内存预算。离线 HTML 内含所有文件，手环通过文件接口按需读取。

静态页面等待触摸或下一次定时事件。快速阅读结束、暂停或关闭时合并保存进度。`node tests/large.mjs` 使用临时生成的三万节点剧本测试跨块阅读、远跳、回溯和续读。

## 文件

Rust 运行时位于 src/。transition.rs 负责切屏，stage.rs 绘制场景，ui.rs 负责控件，story.rs 和 save.rs 处理分页、变量与存档。tools/compiler.mjs 和 routes.mjs 在电脑端编译剧本和路线。tests/ 的交互用例针对随附校准工程。

KernSDK 的许可见 ../KernSDK/LICENSE。桌面预览使用随 SDK 提供的预编译光栅器。交互参考本地 aihong-band，画面、角色和剧本均独立制作。
