// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "ワーカー",
  "workers.detail":
    "サーバーの横で動かすプログラムで、それぞれ専用のトークンを持ちます。登録しても名乗ることしかできません。ライブラリで何をしてよいかは、そのライブラリの所有者が許可します。",
  "workers.off":
    "WAVEFLOW_WORKERS がオフです。ワーカーは登録できますが、オンにするまで接続できません。",
  "workers.name": "ワーカー名",
  "workers.description": "用途(任意)",
  "workers.register": "登録",
  "workers.nameTaken": "同じ名前のワーカーがすでにあります。",
  "workers.error": "ワーカーを保存できませんでした。",
  "workers.tokenOnce":
    "{name} のトークンを今コピーしてください。表示は一度きりです:",
  "workers.none": "登録済みのワーカーはありません。",
  "workers.disabled": "無効",
  "workers.neverSeen": "未接続",
  "workers.lastSeen": "最終接続 {when}",
  "workers.noProtocol": "このサーバーが知るプロトコルを話しません",
  "workers.notSinceToken": "新しいトークン以降は未接続",
  "workers.capabilities": "認識済み: {list}",
  "workers.rotate": "新しいトークン",
  "workers.delete": "削除",
  "workers.deleteConfirm": "{name} を完全に削除",
};
