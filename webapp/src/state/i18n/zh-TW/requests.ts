// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "我的請求",
  "requests.detail": "你向此伺服器請求的唱片，以及每個請求的進展。",
  "requests.section": "音樂庫裡沒有？",
  "requests.sectionDetail":
    "依標題在 MusicBrainz 上查找唱片（可加上藝人以縮小範圍），並向音樂庫請求它沒有的唱片。",
  "requests.look": "在 MusicBrainz 上查找",
  "requests.recordTitle": "唱片標題",
  "requests.recordArtist": "藝人（選填）",
  "requests.setAside": {
    one: "有 {count} 張看起來音樂庫已有，未列出。",
    other: "有 {count} 張看起來音樂庫已有，未列出。",
  },
  "requests.showAll": "仍然列出",
  "requests.libraryUnread":
    "無法確認音樂庫已有的內容，因此沒有排除任何唱片。再次查找即可確認。",
  "requests.looking": "正在詢問 MusicBrainz…",
  "requests.lookFailed": "現在無法詢問 MusicBrainz。請稍後再試。",
  "requests.nothingElse":
    "對於此搜尋，MusicBrainz 沒有列出音樂庫中尚無的內容。",
  "requests.offline": "現在沒有 worker 在線上：請求會等到有 worker 上線為止。",
  "requests.ask": "請求",
  "requests.dialogTitle": "請求 {title}",
  "requests.note": "給決定者的留言",
  "requests.noteHint": "選填。例如你想要的版本。",
  "requests.send": "送出請求",
  "requests.mine": "查看我的請求",
  "requests.error.off": "此音樂庫不再接受請求。",
  "requests.error.already": "你已經請求過這張唱片。",
  "requests.error.limit":
    "你在此音樂庫中進行中的請求已達上限。請等待部分請求結束，或撤回一個。",
  "requests.error.failed": "無法送出請求。",
  "requests.error.unanswered":
    "伺服器未及時回應，請求可能已被接收。再次送出前請先查看你的請求。",
  "requests.state.pending": "等待核准",
  "requests.state.queued": "已核准，等待 worker",
  "requests.state.claimed": "正在取得",
  "requests.state.delivering": "正在交付",
  "requests.state.publishing": "正在加入音樂庫",
  "requests.state.succeeded": "已加入音樂庫",
  "requests.state.notFound": "找不到",
  "requests.state.failed": "失敗",
  "requests.state.refused": "已拒絕",
  "requests.state.cancelled": "已取消",
  "requests.state.expired": "已放棄",
  "requests.state.merged": "已併入另一個請求",
  "requests.state.withdrawn": "已撤回",
  "requests.none": "你還沒有請求任何內容。",
  "requests.search": "搜尋唱片",
  "requests.withdraw": "撤回",
  "requests.withdrawFailed": "無法撤回請求。",
  "requests.inLibrary": "在 {library} 中",
  "requests.yourNote": "你的留言：{note}",
};
