// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} 個版本", other: "{count} 個版本" },
  "versions.title": "版本",
  "versions.note":
    "同一錄音存在於多個檔案中。其中一個在所有清單裡代表這首曲目；其餘檔案仍可透過各自的連結以及包含它們的播放清單播放。",
  "versions.standing": "顯示中",
  "versions.pinned": "已釘選",
  "versions.received": "已接收",
  "versions.filed": "在磁碟上",
  "versions.pin": "顯示這一個",
  "versions.unpin": "取消釘選",
  "versions.pinFailed": "無法儲存所選項目。",
  "versions.loadError": "無法載入版本。",
  "duplicates.total": {
    one: "{count} 首曲目有多個版本",
    other: "{count} 首曲目有多個版本",
  },
  "duplicates.nothing": "沒有曲目有多個版本。",
  "duplicates.note":
    "每一組是存在於多個檔案中的同一錄音。釘選某個版本後，所有清單都會顯示它。這裡只能刪除伺服器接收的檔案，不能刪除放在磁碟上的檔案，也不能刪除曲目的最後一個版本。",
  "duplicates.notYours": "只有音樂庫的擁有者和管理者可以檢視其重複項目。",
  "duplicates.exact": "位元組相同",
  "duplicates.more": "顯示更多",
  "duplicates.delete": "刪除檔案",
  "duplicates.confirmTitle": "要刪除此檔案嗎？",
  "duplicates.confirmBody":
    "檔案及其曲目將被刪除，且無法復原。再次傳送同一檔案會成為一首新曲目。",
  "duplicates.cost":
    "將一併刪除（涵蓋所有帳號）：{list}。它們不會轉移到保留的版本上。",
  "duplicates.cost.favorites": {
    one: "{count} 個最愛",
    other: "{count} 個最愛",
  },
  "duplicates.cost.ratings": { one: "{count} 個評分", other: "{count} 個評分" },
  "duplicates.cost.playlists": {
    one: "{count} 個播放清單項目",
    other: "{count} 個播放清單項目",
  },
  "duplicates.costNone": "此版本上沒有任何設定：沒有最愛、評分或播放清單項目。",
  "duplicates.blocked.last": "這是該曲目的唯一版本，無法在此刪除。",
  "duplicates.blocked.upload": "同一檔案正在上傳。請在上傳結束後再試一次。",
  "duplicates.blocked.expired":
    "同一檔案的一次上傳已過期。刪除時會先清理它，若無法清理則拒絕刪除。",
  "duplicates.blocked.publishing":
    "有工作節點正在發布此檔案。請在其完成後再試一次。",
  "duplicates.confirm": "刪除",
  "duplicates.deleted": "已刪除。",
  "duplicates.took": "一併刪除：{list}。",
  "duplicates.deletedPending":
    "曲目已刪除。磁碟尚未釋放該檔案；伺服器會自行重試。",
  "duplicates.deletedLeft":
    "曲目已刪除。該檔案已不屬於伺服器可以移除的檔案，將保留在磁碟上。",
  "duplicates.refused":
    "未刪除：音樂庫正在掃描、這是最後一個版本，或檔案正在使用中。請稍後再試。",
  "duplicates.unavailable": "磁碟沒有回應。未刪除任何內容；請再試一次。",
  "duplicates.gone":
    "此檔案已無法在此刪除：它已不存在，或已不是伺服器接收的那個檔案。",
  "duplicates.failed": "無法刪除該檔案。",
  "duplicates.previewFailed": "無法讀取刪除將帶走的內容。",
};
