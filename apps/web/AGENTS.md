<!--VITE PLUS START-->

# Using Vite+, the Unified Toolchain for the Web

This project is using Vite+, a unified toolchain built on top of Vite, Rolldown, Vitest, tsdown, Oxlint, Oxfmt, and Vite Task. Vite+ wraps runtime management, package management, and frontend tooling in a single global CLI called `vp`. Vite+ is distinct from Vite, and it invokes Vite through `vp dev` and `vp build`. Run `vp help` to print a list of commands and `vp <command> --help` for information about a specific command.

Docs are local at `node_modules/vite-plus/docs` or online at https://viteplus.dev/guide/.

## Built-in Commands vs Scripts

`vp <name>` runs a built-in command. `vp run <name>` runs a `package.json` script or a `vite.config.ts` task. Scripts cannot overwrite built-ins, so `vp dev` and `vp run dev` may do different things. Check `package.json` and `vite.config.ts` first, and run `vp run <name>` when the project defines a script or task with that name.

## Imports

Import `defineConfig` from `vite-plus` in `vite.config.ts`. Import test APIs from `vite-plus/test`, for example `import { describe, expect, it } from 'vite-plus/test'`, not from `vitest`. A single `vite-plus` install provides them.

## Running Scripts

Run TypeScript and JavaScript files with `vpx <file>`, for example `vpx ./scripts/seed.ts --dry-run`. It handles enums, decorators, JSX, and tsconfig `paths`, so do not add `tsx` or `ts-node` to run scripts. `vpx --watch <file>` reruns the file when a file it uses changes, in place of `tsx watch`. `vp node <file>` runs plain Node.js.

## Tool Versions

Run `vp toolchain` to show versions and relationships in the active Vite+
release. Add a tool name to select part of the graph. For example, run
`vp toolchain vite`. Use `--global` to ignore the local `vite-plus` package. Use
`vp why <package>` to show the package-manager dependency graph.

## Review Checklist

- [ ] Run `vp install` after pulling remote changes and before getting started.
- [ ] Run `vp check` and `vp test` to format, lint, type check and test changes.
- [ ] Check if there are `vite.config.ts` tasks or `package.json` scripts necessary for validation, run via `vp run <script>`.
- [ ] If setup, runtime, or package-manager behavior looks wrong, run `vp env doctor` and include its output when asking for help.

<!--VITE PLUS END-->

<!-- 项目规范 开始 -->

# 项目规范

## 目录结构与核心文档

- `DESIGN.md`：项目设计规范（Design Tokens、配色、排版、间距、动效与组件视觉约定）。
- `src/routes/`（或 `app/routes/`）：TanStack Router 文件路由与 Server Routes；自动生成的路由树文件（如 `routeTree.gen.ts`）不要手工修改。
- `src/features/<feature>/`：按业务功能聚合的组件、Hooks、Query 配置与局部类型。
- `src/components/ui/`：shadcn/ui 基础组件，非必要不直接魔改。
- `src/components/`：跨业务复用的通用 UI 组件。
- `src/lib/`：纯工具函数、客户端请求封装、通用格式化逻辑。
- `test/`：测试目录，对于测试的组件文件结构需要保持和`src`一致，例如有`src/components/xxx.tsx`，就需要有`test/components/xxx.test.ts`


## 数据保鲜时间等级规范（TanStack Query）

- **集中标准：** 统一在 `src/lib/query-freshness.ts` 中维护 `STALE_TIME`、`GC_TIME` 与 `getFreshnessPolicy(tier)`，**禁止在 `queryOptions`、`useQuery` 或 `QueryClient` 中直接硬编码 `staleTime` / `gcTime` 魔法数字**。
- **等级划分（按数据更新频率）：**
  - `REALTIME`（`0` / `gcTime: 1m`）：扫码登录状态、短期有效音频直链、实时任务进度等强实时数据。
  - `SHORT`（`1m` / `gcTime: 5m`）：榜单、每日推荐、最近播放等高频变动数据。
  - `STANDARD`（`5m` / `gcTime: 15m`，全局默认）：搜索结果、在线歌单详情、收藏列表等常规业务数据。
  - `LONG`（`30m` / `gcTime: 1h`）：歌手/专辑详情、歌曲基础元数据、用户个人资料等低频变动数据。
  - `STATIC`（`24h` / `gcTime: 24h`）：歌词文本、曲风分类字典、系统字体列表等准静态数据。
  - `IMMUTABLE`（`Infinity` / `gcTime: Infinity`）：不可变静态快照，或完全由显式 `invalidateQueries` 触发更新的数据。

## 自定义主题与样式规范（必遵）

项目已支持 **明暗外观、自定义主题色、动态圆角、自定义字体、页面字号缩放** 五维主题定制（定义位于 `src/styles/app.css`）。编写或修改任何 UI 样式时必须严格遵守以下约束，避免硬编码样式破坏主题一致性：

- **明暗外观（`html[data-theme]`）：**
  - 背景、文字、边框、阴影一律使用语义 Token（`bg-bg-base` / `bg-bg-surface` / `bg-bg-interactive` / `bg-bg-card-elevated`、`text-text-base` / `text-text-bright` / `text-text-secondary` / `text-text-muted`、`border-border-dark` / `border-border-light`、`shadow-[var(--shadow-medium)]` / `shadow-[var(--shadow-heavy)]`）。
  - **禁止硬编码 `bg-white`、`bg-black`、`text-white`、`text-black`、`#121212`、`#ffffff` 等绝对色值**（仅图片/封面之上的暗色遮罩层如 `bg-black/55` 除外）。
- **自定义主题色（`--color-brand` / `--color-on-brand`）：**
  - 主操作按钮、激活态（选中 Tab、分段开关激活项、滑块进度条、高亮强调）统一使用 `bg-brand` / `text-brand` / `border-brand`。
  - **在 `bg-brand` 背景上严禁硬编码 `text-black` 或 `text-white`，必须使用 `text-on-brand`**（系统会根据主题色亮度自动计算高对比度前景色）；`bg-negative` 上对应使用 `text-on-negative`。
  - **语义色与主题色解耦：** 成功态（如 Toast 成功图标、无损音质标识）使用 `positive`（`text-positive` / `bg-positive`），警告/错误/提示使用 `warning` / `negative` / `announcement`，不要复用 `brand`。
  - **已选中态禁止被 hover 覆盖：** Tab、分段按钮等已激活元素不要叠加改变文字/背景对比度的 hover 效果（使用 `data-[state=inactive]:hover:...` 限定未选中态）。
- **动态圆角（`html[data-radius]`）：**
  - 交互控件（按钮、输入框、选择器、Tab、分段控件、列表/菜单项、标签徽标）：统一使用 `rounded-[var(--radius-control)]`。
  - 页面容器与卡片（侧边栏面板、内容卡片、空状态框）：统一使用 `rounded-[var(--radius-surface)]`。
  - 浮层与弹窗（Dialog、Popover、ContextMenu、SelectContent、Tooltip）：统一使用 `rounded-[var(--radius-overlay)]`。
  - 媒体封面（专辑/歌单封面、歌曲缩略图）：统一使用 `rounded-[var(--radius-media)]`。
  - **禁止随意硬编码 `rounded-md`、`rounded-lg`、`rounded-[8px]` 或 `rounded-full` 替代上述四类动态圆角**（仅艺术家圆形头像、滑块轨道/圆点、纯圆形色块保留 `rounded-full`）。
- **自定义字体（`--font-sans` / `--font-title`）：**
  - 默认继承 `--font-sans`，标题使用 `font-[family-name:var(--font-title)]`，**禁止在组件中硬编码具体字体族名称**（字体列表预览项除外）。
- **页面字号缩放（`rem` 字号 + 固定间距）：**
  - `src/styles/app.css` 已固定 `--spacing: 4px`，以保证缩放字号时容器间距、封面与图标尺寸不变形。
  - **所有文字大小必须使用 `rem`（如 `text-[0.75rem]`、`text-[0.875rem]`、`text-[0.9375rem]` 或 Tailwind 标准 `text-sm` / `text-base`），严禁硬编码 `text-[12px]`、`text-[14px]` 等 `px` 字号**。
  - 避免定义自定义 `--text-*` 工具类名，防止与 `tailwind-merge` 的颜色类合并规则冲突。

## 架构和编码规范

### 业务逻辑与 UI 分离（必遵）

- **UI 组件（`components/`、`features/<name>/components/`）：** 只负责渲染视图、布局、样式和交互事件转发，保持组件纯粹、可复用。禁止在纯展示组件内直接调用 `createServerFn`、数据库逻辑、复杂数据聚合或硬编码业务规则。
- **业务逻辑与状态（`features/<name>/hooks/`、`queries/`、`utils/`）：** 数据请求（TanStack Query `queryOptions` / `useQuery` / `useMutation`）、表单校验、状态流转与衍生计算统一抽离到自定义 Hook 或独立逻辑文件中；复杂数据转换抽离为纯函数。
- **路由层（`src/routes/`）：** 只负责参数校验（`validateSearch`）、挂载 `loader` 预加载、鉴权守卫和组合页面级组件，不堆积业务实现。
- **服务端层（`src/server/`）：** 封装 `createServerFn`、数据库读写（Drizzle ORM）、外部 API 调用与权限校验，向前端返回整理好的类型化数据。

### 组件复用与抽象原则

- **先查后写：** 新增 UI 组件或工具函数前，先搜索 `src/components/ui/`、`src/components/` 和对应 `src/features/`，确认是否已有可复用实现；优先复用或组合现有组件，不要重复造轮子；优先使用shadcn中提供了的基础组件，如果没有则进行添加。
- **合理抽象（避免过度封装）：** 相似结构在**超过 2 处**使用或明确会跨模块复用时再抽离到 `src/components/`；仅限当前业务使用的保留在 `src/features/<name>/components/`。
- **组合优于巨型 Props：** 优先使用 `children`、插槽或 `cva` / `className` 透传扩展变体，避免往一个通用组件里堆砌大量 `isXxx` 布尔开关。

### 命名样式

- **路由与数据流：** 遵循 TanStack Router 类型安全路由规范；与 TanStack Query 协作时明确缓存 key 管理与失效刷新逻辑，避免无意义的 `useEffect` 拉取数据。
- **文件与代码命名：** 工具函数与普通模块文件使用 `kebab-case`（如 `use-mobile.ts`、`format-date.ts`）；组件与类型使用 `PascalCase`，变量与函数使用 `camelCase`，自定义 Hook 以 `use` 开头。
- **TypeScript：** 保持严格类型，避免滥用 `any`；跨边界数据结构（Server Fn 入参/出参、组件 Props）显式声明类型。
- **UI 与样式开发：** 任何涉及页面布局、组件外观、配色、字体、间距或动效的修改，**动手前必须先阅读根目录的 `DESIGN.md`**，严格复用其中定义的 Design Tokens 与语义化变量，避免硬编码魔法值。
- **冲突优先级：** 视觉与交互细节以 `DESIGN.md` 为准；工程边界、路由与代码规范以 `AGENTS.md` 为准。

## 约束与禁忌

- **不要擅自添加或升级依赖**，除非任务明确需要且现有包无法满足。
- **不要修改无关文件**，保持改动范围聚焦当前任务。
- **不要在客户端代码中引入服务端专属依赖或敏感环境变量**，环境变量统一通过规范方式读取且不提交敏感信息。
- **不要用 `@ts-ignore`、`@ts-expect-error` 或 `eslint-disable` 掩盖错误**，除非明确说明原因且确实必要。
- **不要擅自修改 `DESIGN.md`**，除非任务明确要求更新设计系统；如果现有需求与 `DESIGN.md` 冲突，先说明冲突点并请求确认。
- **不要为了省事把数据获取、状态管理和大段 TSX 混写在同一个组件文件中**；当单个组件出现明显业务状态或超过约 200 行时，主动按职责拆分为「展示组件 + Hook/逻辑模块」。
- **优先使用 `vp` 命令而非直接绕过工具链**（如用 `vp check` 代替零散的 Lint/格式化命令，用 `vp add`/`vp install` 管理依赖）。
- **不要擅自新增重复的 Lint / 格式化配置文件或额外引入同类工具包**，优先沿用项目现有的 `vp` 统一配置。
- **禁止使用原生组件**
- **禁止使用跳转链接的悬停时的下划线装饰**
- **禁止使用纯文字的loading动画**，并且全局的loading效果要统一
- **尽量不要自行封装函数库，如果安装的依赖中已经提供了解决方案，则优先使用这些**

## 工作流偏好

- 涉及路由结构调整、数据库 Schema 变更或多文件重构时，**先给简要方案再修改代码**。
- 完成后简明总结：修改了哪些文件、运行了哪些验证命令及结果、还有哪些潜在风险或待确认项。

<!-- 项目规范 结束 -->
