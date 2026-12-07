# PC 任意画幅实验（原版 1.3.34）

2026-12-07。仅对本分支的 Windows 实验代码与本机原始 1.3.34 有效；默认路径、其它 IPA、Android 与 iOS 均不变。

## 入口与开关

- `TOUCHHLE_DS_ARBITRARY_ASPECT=1`（任何非 `0` 值）+ `--screen-size=WxH`（**肖像**逻辑点，如 16:9 用 `320x569`）。两者缺一不启用。
- 仅当 bundle 为 `com.ea.deadspace.bv` 且版本为 `1.3.34` 时生效；其它 IPA 打印一条日志后保持原路径。
- 窗口尺寸可用现有 `TOUCHHLE_DS_OUTPUT_WIDTH/HEIGHT` 指定；不指定时 `--screen-size` 会按现有方向逻辑自动得到 `H*2 x W*2` 的横屏窗口。
- 默认关闭；`TOUCHHLE_DS_ARBITRARY_ASPECT=0` 或不传即原行为。

## Host 侧

- `src/frameworks/uikit/ui_screen.rs`：开关启用时 `UIScreen.bounds` 返回 `--screen-size` 的肖像尺寸（默认仍是设备档 320x480）。来宾因此按新尺寸布局 EAGL 视图，`CAEAGLLayer` 边界随之为新尺寸，现有 `EAGLContext renderbufferStorage:fromDrawable:`（`src/frameworks/opengles/eagl.rs`）按 `bounds * scale_hack` 分配真实 drawable，来宾 `glViewport` 由 `OpenGLESRenderer::SetFrameBuffer`→`im::gles::Viewport(0,0,w,h)` 跟随。
- `src/window.rs::screen_scale`：实验下保留设备 contents scale（iPhone 4S = 2），与默认 320x480 运行的 UI 布局一致。
- 旋转/触控仍走既有 `viewport()`/`rotation_matrix()`；本实验不写死设备名，按实际比例工作。

## 原版证据与策略

反编译与指令证据见 `D:/DeadSpaceR6/report/arbitrary-aspect-20261207/`（`re-evidence/` 与 README）。

- 3D 投影：`GameWorld` 构造（0x0001e838）把**显示横屏**宽高比（原版 480/320 = 1.5）交给 `CameraController::SetAspect`（0x0007a464），再经 `ApplyPerspective`/`SetFOV`/`SetClip` 调 `m3g::Camera::SetPerspective`（0x004da734，本实验的断点站）。`Camera::UpdateCachedProjectionTransform`（0x004da868）用 `m00 = cot(fov/2)/aspect`、`m11 = cot(fov/2)` 建缓存矩阵，FOV 单位为度（半角乘 `0x3c0efa35 = pi/360`）。
- 因此宽于 3:2 时原版的 `m11` 不变、`m00` 随 aspect 变小，天然就是“固定垂直视野、扩左右”，**不需要改来宾**；只需让来宾真正看到更大的有效 drawable。
- 窄于 3:2 时原版会缩小显示垂直范围；实验在 `SetPerspective` 的 `stm sb,{r1,r2,r3}` 前把 fov 按 `2*atan(tan(fov/2) * 1.5 / aspect)` 放大，固定显示水平范围并扩展上下。
- `CameraController::ScreenToWorldSpace`（0x0007a0d8）取同一 `Camera::GetProjection` 缓存矩阵求逆，`Frustum`（0x001a13e4）与触控/拾取射线因此与投影一致，不需要第二套参数。
- 既有 GLES2 finite-far 修复（`ds_shader_projection`，0x005675e0/0x0056763c）保留不变。

## 指纹与安全边界

- 断点仅在导出的 `__ZN3m3g6Camera14SetPerspectiveEffff` 等于 0x004da734 且该函数全部 10 条原始指令逐字匹配后安装；否则不改。
- 断点站 0x004da744。命中后只在 `sb == this + 0x16c` 且相机 aspect 与来宾有效显示比一致（±0.01）时改写 fov，并原样重放 `stm`；r1 保持原值，GPR/内存副作用与原始函数一致。
- 非目标相机（例如 aspect 1.5 的菜单相机）原样保留。

## 跨端共享契约（iOS/Android 接入点）

比例/视野策略在 `src/ds_aspect_policy.rs`，纯 Rust、无平台 API、无设备名/比例档位串，输入只有**有效游戏视口**（安全区扣减后的矩形）的像素宽高：

- `display_aspect(width, height)`：连续比值。
- `fov_degrees_for_display(original_fov_deg, base_aspect, display_aspect)`：宽于基准返回 `None`（保持原垂直视野）；窄于基准返回放大后的垂直 FOV（保持显示水平视野、上下扩展）。方形/折叠/分屏窗口自然落到窄分支。
- 基准 `DEAD_SPACE_BASE_ASPECT = 1.5`。整数渲染倍率只改像素密度，不得传入该函数；GPU 容量下降时按同一比例缩小内部分辨率并保持输入映射。

平台各自负责：真实 drawable/renderbuffer 及其在 resize/转向/split view/折叠时的重建；系统报告的安全区与由此得到的有效视口；窗口/触摸坐标到来宾视口的映射；HUD 在安全区内的放置。Windows 当前用 `Window::viewport()`/`rotation_matrix()` 完成映射，iOS/Android 接入时应调用同一 `ds_aspect_policy`，不要复制公式。Windows 只模拟矩形 drawable 与安全区，不宣称通过真实刘海/曲面/折叠中缝；安全区只能以平台实际报告为准。

## 正式启动入口（launcher）

普通 PC R6 启动器新增可选配置键 `arbitrary_aspect=1`（默认 0，保持 3:2）。启用时 `LaunchGame` 按用户选定的**实际输出像素**推导来宾肖像尺寸（短边固定 320，长边 `round(320 * outputW / outputH)`），传入 `--screen-size` 并设置 `TOUCHHLE_DS_ARBITRARY_ASPECT=1`；渲染倍率仍由现有 `--scale-hack` 控制并保持同一比例。`--screen-size` 只在启用该键时传入；运行时 `prime` 仍要求原版 1.3.34 bundle/version 与整段指令指纹，`UIScreen`/scale 钩子只认 `armed()`，所以其它 IPA 即使继承开关也不会被改尺寸。

隔离回归入口：`DeadSpace Launcher.exe --launch --documents <私有目录>`（测试用，跳过交互式 review，子进程隐藏；保留正常 launch 路径）。证据见 `D:/DeadSpaceR6/report/arbitrary-aspect-20261207/`。

## 验收与证据

- `D:/DeadSpaceR6/report/arbitrary-aspect-20261207/`：同机位 3:2 / 16:9 / 16:10 / 21:9 / 4:3 / Duo 2034x1398、左/右横屏、实际有效像素尺寸、无边缘黑条、准星圆度、HUD 布局、MAE 指标与复现命令。
- Windows 只能模拟矩形 drawable 与居中安全区；Duo 真机异形遮罩/折叠、iOS 实际窗口尺寸变化后的重建仍是后续边界。实时窗口尺寸变化的来宾重排当前未接通（原 app 不在窗口变化时重跑布局），iOS 下一步需在 scene/window 尺寸变化时重建 drawable 并重跑布局。

## 三档分辨率模式

启动器新增互斥 `resolution_mode`：`native`（原味，原生画幅 1×，等比适配窗口）、`smart`（智能，按所选目标输出高计算 1080p=4×/1440p=6×/2160p=8×，仅原版 1.3.34 用真画幅）、`custom`（自定义，沿用原输出/倍率控件，`arbitrary_aspect=1` 为自定义内真画幅选择）。旧 INI 无新键时一次映射：无 `scale` → smart，`arbitrary_aspect=1` → smart，否则 custom。智能不再用物理桌面高；实测 4K 桌面 + 1080p → 4×、glViewport 1280×2276、显示 2276×1280。MSAA/AF/纹理独立。

