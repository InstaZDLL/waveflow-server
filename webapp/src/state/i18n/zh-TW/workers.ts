// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "工作程式",
  "workers.detail":
    "在伺服器旁執行的程式,每個都有自己的權杖。註冊後它只能打招呼:它在某個媒體庫中能做什麼,由該媒體庫的擁有者授予。",
  "workers.off":
    "WAVEFLOW_WORKERS 已關閉:可以註冊工作程式,但在開啟之前它們都無法連線。",
  "workers.name": "工作程式名稱",
  "workers.description": "用途(選填)",
  "workers.register": "註冊",
  "workers.nameTaken": "已有同名的工作程式。",
  "workers.error": "無法儲存工作程式。",
  "workers.tokenOnce": "請立即複製 {name} 的權杖。它只顯示一次:",
  "workers.none": "尚未註冊工作程式。",
  "workers.disabled": "已停用",
  "workers.neverSeen": "從未連線",
  "workers.lastSeen": "上次連線 {when}",
  "workers.noProtocol": "不使用本伺服器支援的任何協定",
  "workers.notSinceToken": "換新權杖後尚未連線",
  "workers.capabilities": "已識別:{list}",
  "workers.rotate": "新權杖",
  "workers.delete": "刪除",
  "workers.deleteConfirm": "永久刪除 {name}",
};
