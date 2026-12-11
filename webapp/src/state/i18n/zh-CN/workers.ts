// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "工作程序",
  "workers.detail":
    "在服务器旁运行的程序,每个都有自己的令牌。注册后它只能打招呼:它在某个媒体库中能做什么,由该媒体库的所有者授予。",
  "workers.off":
    "WAVEFLOW_WORKERS 已关闭:可以注册工作程序,但在开启之前它们都无法连接。",
  "workers.name": "工作程序名称",
  "workers.description": "用途(可选)",
  "workers.register": "注册",
  "workers.nameTaken": "已有同名的工作程序。",
  "workers.error": "无法保存工作程序。",
  "workers.tokenOnce": "请立即复制 {name} 的令牌。它只显示一次:",
  "workers.none": "尚未注册工作程序。",
  "workers.disabled": "已停用",
  "workers.neverSeen": "从未连接",
  "workers.lastSeen": "上次连接 {when}",
  "workers.noProtocol": "不使用本服务器支持的任何协议",
  "workers.notSinceToken": "换新令牌后尚未连接",
  "workers.capabilities": "已识别:{list}",
  "workers.rotate": "新令牌",
  "workers.delete": "删除",
  "workers.deleteConfirm": "永久删除 {name}",
};
