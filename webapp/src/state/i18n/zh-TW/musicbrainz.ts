// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "從與每張專輯相符的發行版本中，補充檔案裡缺少的類型和最初發行日期。您的檔案絕不會被修改，標籤一律優先。",
  "mb.givesCredits":
    "與發行版本中的曲目配對的曲目還會取得 MusicBrainz 中的製作人員資訊，顯示在其屬性中。",
  "mb.givesCovers":
    "沒有封面的專輯會取得其發行版本（若沒有，則為其發行群組）在 Cover Art Archive 中的正面封面（如果有的話）。在您的檔案中找到的封面一律會取代它。",
  "mb.notYours": "只有此音樂庫的擁有者或管理者才能決定補充哪些內容。",
  "mb.enrol": "將此音樂庫與 MusicBrainz 比對",
  "mb.enrolDetail":
    "每張專輯的標題和藝人會傳送到 musicbrainz.org，每秒一個請求。不會傳送任何關於您或您收聽內容的資訊。",
  "mb.unavailable":
    "此伺服器已關閉該功能。管理員可透過 WAVEFLOW_MUSICBRAINZ 啟用。",
  "mb.fillsNothing":
    "此伺服器不補充類型、日期、封面和製作人員：目前接受專輯不會改變任何內容。",
  "mb.autoApply": "此伺服器會自動套用確定的比對結果。",
  "mb.filters": "比對結果",
  "mb.state.confident": "確定",
  "mb.state.pending": "待確認",
  "mb.state.applied": "已套用",
  "mb.state.rejected": "已拒絕",
  "mb.state.no_match": "未找到",
  "mb.reason.noLongerConfident": "專輯已變更，與此發行版本的比對不再確定。",
  "mb.reason.datedEarlier":
    "您的檔案標註的年份早於此唱片的發行：可能是另一張同名唱片。",
  "mb.status.accepting": {
    one: "還有 {count} 張已接受的專輯待套用。",
    other: "還有 {count} 張已接受的專輯待套用。",
  },
  "mb.status.running": "正在比對：{total} 張專輯中已完成 {done} 張。",
  "mb.status.unreachable": "MusicBrainz 沒有回應。其餘專輯稍後再查詢。",
  "mb.status.asked": "已送出。沒有掃描進行時即開始。",
  "mb.status.left": {
    one: "還有 {count} 張專輯尚未比對。",
    other: "還有 {count} 張專輯尚未比對。",
  },
  "mb.status.done": {
    one: "已比對 {count} 張專輯。",
    other: "已比對 {count} 張專輯。",
  },
  "mb.run": "立即比對",
  "mb.acceptAll": "全部接受",
  "mb.confirmAcceptAll": {
    one: "確認：接受 {count} 張專輯",
    other: "確認：接受 {count} 張專輯",
  },
  "mb.empty": "這裡沒有專輯。",
  "mb.more": "更多專輯",
  "mb.tracks": { one: "{count} 首曲目", other: "{count} 首曲目" },
  "mb.paired": {
    one: "{count} 首曲目中相符 {paired} 首",
    other: "{count} 首曲目中相符 {paired} 首",
  },
  "mb.openRelease": "在 MusicBrainz 上查看「{title}」",
  "mb.gave": "以下列內容補充缺少的項目：{facts}",
  "mb.wouldGive": "將補充缺少的內容：{facts}",
  "mb.credits": "曲目製作人員",
  "mb.givesNothing": "此發行版本沒有可補充的內容",
  "mb.score": "相符度 {score}",
  "mb.namedByFiles": "由您的檔案指明",
  "mb.nothingFound": "在 MusicBrainz 上未找到",
  "mb.outdated": "專輯在比對之後已變更。",
  "mb.accepting": "已接受，等待處理",
  "mb.accept": "接受",
  "mb.reject": "拒絕",
  "mb.undo": "復原",
  "mb.retry": "重新尋找",
  "mb.failed": "操作失敗，請再試一次。",
  "mb.off": "此伺服器或此音樂庫已關閉 MusicBrainz。",
  "mb.unfit":
    "MusicBrainz 已沒有此發行版本，或此專輯中沒有它的任何曲目。重新尋找可能會找到另一個。",
  "mb.unreachable": "MusicBrainz 沒有回應，請稍後再試。",
  "mb.moved": "此專輯在此期間已變更，現在顯示的是最新狀態。",
  "mb.kinds": "比對的對象",
  "mb.kind.albums": "專輯",
  "mb.kind.artists": "演出者",
  "mb.state.accepted": "已接受",
  "mb.artists.detail":
    "演出者不會被自動接受：兩個樂團可能同名。接受之前，請先查看用來區分同名演出者的資訊。",
  "mb.artists.empty": "這裡沒有演出者。",
  "mb.artists.more": "更多演出者",
  "mb.artists.evidence": {
    one: "{count} 張已比對的專輯署名此演出者",
    other: "{count} 張已比對的專輯署名此演出者",
  },
  "mb.artists.byName": "僅憑名稱找到",
  "mb.artists.open": "在 MusicBrainz 上查看「{name}」",
  "mb.artists.acceptCredited": "接受有專輯佐證的演出者",
  "mb.artists.confirmAcceptCredited": {
    one: "確認：接受 {count} 位演出者",
    other: "確認：接受 {count} 位演出者",
  },
  "mb.artists.unfit": "MusicBrainz 已沒有此演出者。重新尋找可能會找到另一位。",
  "mb.artists.moved":
    "此演出者在此期間已變更，現在顯示的是最新狀態。如果其檔案已變更，請重新尋找。",
  "mb.artists.batchMoved":
    "專輯可佐證的演出者在此期間已有變動。請核對數量後再次確認。",
};
