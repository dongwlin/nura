# nura

`nura` 是一个本地优先的喝水 / 久坐提醒桌面应用，基于 Tauri 2、React 19、TypeScript 和 SQLite。

应用把主界面、提醒窗口、托盘快捷动作和后台调度接到同一套本地状态与命令上，用来帮助用户在办公期间按节奏喝水和起身活动。

## 功能概览

- 两条独立提醒节奏：喝水提醒、起身提醒
- Dashboard：查看今日完成次数、下次到期时间、提醒状态与快捷动作
- Settings：配置提醒开关、提醒间隔、静默时段、空闲暂停、开机自启
- Reminder Window：支持直接完成提醒或稍后 10 分钟
- Tray：支持打开主界面、记录喝水、记录起身、暂停 30 分钟、退出应用
- History / Stats：查看本地活动日志、提醒历史、今日 / 本周统计与近 7 天趋势
- SQLite 本地持久化：应用重启后保留设置、提醒状态和历史记录

## 技术栈

- 前端：React 19、TypeScript、Vite
- 桌面壳层：Tauri 2
- 后端：Rust、rusqlite
- 测试：Vitest、Testing Library

## 开发前准备

开始开发前请确保本机已安装：

- Node.js
- pnpm
- Rust stable toolchain
- Tauri 2 对应平台构建依赖

## 开发步骤

安装依赖：

```bash
pnpm install
```

启动前端开发服务器：

```bash
pnpm dev
```

启动完整桌面应用开发模式：

```bash
pnpm tauri dev
```

运行前端测试：

```bash
pnpm test
```

构建前端产物：

```bash
pnpm build
```

构建桌面应用安装包：

```bash
pnpm tauri build
```

## 数据与重置

应用会在 Tauri 的 `app_data_dir()` 下创建本地数据库文件 `nura.db`。

如果需要以全新状态重新验收，可以先退出应用，再删除该数据库文件后重新启动。

## 目录说明

```text
src/                          React 页面、类型与前端服务封装
src-tauri/src/                Rust 命令、数据库、领域模型与系统服务
docs/specs/hydration-break-reminder/  需求、设计与任务拆分
```
