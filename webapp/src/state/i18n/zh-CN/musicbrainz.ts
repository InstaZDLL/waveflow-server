// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "从与每张专辑匹配的发行版本中，补充文件里缺少的流派和最初发行日期。您的文件绝不会被修改，标签始终优先。",
  "mb.givesCredits":
    "与发行版本中的曲目配对的曲目还会获得 MusicBrainz 中的制作人员信息，显示在其属性中。",
  "mb.givesCovers":
    "没有封面的专辑会获得其发行版本（若没有，则为其发行组）在 Cover Art Archive 中的正面封面（如果有的话）。在您的文件中找到的封面始终会取代它。",
  "mb.notYours": "只有此音乐库的所有者或管理者才能决定补充哪些内容。",
  "mb.enrol": "将此音乐库与 MusicBrainz 比对",
  "mb.enrolDetail":
    "每张专辑的标题和艺人会发送到 musicbrainz.org，每秒一个请求。不会发送任何关于您或您收听内容的信息。",
  "mb.unavailable":
    "此服务器已关闭该功能。管理员可通过 WAVEFLOW_MUSICBRAINZ 启用。",
  "mb.fillsNothing":
    "此服务器不补充流派、日期、封面和制作人员：目前接受专辑不会改变任何内容。",
  "mb.autoApply": "此服务器会自动应用确定的匹配。",
  "mb.filters": "匹配结果",
  "mb.state.confident": "确定",
  "mb.state.pending": "待核对",
  "mb.state.applied": "已应用",
  "mb.state.rejected": "已拒绝",
  "mb.state.no_match": "未找到",
  "mb.reason.noLongerConfident": "专辑已更改，与此发行版本的匹配不再确定。",
  "mb.reason.datedEarlier":
    "您的文件标注的年份早于此唱片的发行：可能是另一张同名唱片。",
  "mb.status.accepting": {
    one: "还有 {count} 张已接受的专辑待应用。",
    other: "还有 {count} 张已接受的专辑待应用。",
  },
  "mb.status.running": "正在比对：{total} 张专辑中已完成 {done} 张。",
  "mb.status.unreachable": "MusicBrainz 没有响应。其余专辑稍后再查询。",
  "mb.status.asked": "已提交。没有扫描进行时即开始。",
  "mb.status.left": {
    one: "还有 {count} 张专辑未比对。",
    other: "还有 {count} 张专辑未比对。",
  },
  "mb.status.done": {
    one: "已比对 {count} 张专辑。",
    other: "已比对 {count} 张专辑。",
  },
  "mb.run": "立即比对",
  "mb.acceptAll": "全部接受",
  "mb.confirmAcceptAll": {
    one: "确认：接受 {count} 张专辑",
    other: "确认：接受 {count} 张专辑",
  },
  "mb.empty": "这里没有专辑。",
  "mb.more": "更多专辑",
  "mb.tracks": { one: "{count} 首曲目", other: "{count} 首曲目" },
  "mb.paired": {
    one: "{count} 首曲目中匹配 {paired} 首",
    other: "{count} 首曲目中匹配 {paired} 首",
  },
  "mb.openRelease": "在 MusicBrainz 上查看“{title}”",
  "mb.gave": "用以下内容补充缺少的项目：{facts}",
  "mb.wouldGive": "将补充缺少的内容：{facts}",
  "mb.credits": "曲目制作人员",
  "mb.givesNothing": "此发行版本没有可补充的内容",
  "mb.score": "匹配度 {score}",
  "mb.namedByFiles": "由您的文件指明",
  "mb.nothingFound": "在 MusicBrainz 上未找到",
  "mb.outdated": "专辑在比对之后已更改。",
  "mb.accepting": "已接受，等待处理",
  "mb.accept": "接受",
  "mb.reject": "拒绝",
  "mb.undo": "撤销",
  "mb.retry": "重新查找",
  "mb.failed": "操作失败，请重试。",
  "mb.off": "此服务器或此音乐库已关闭 MusicBrainz。",
  "mb.unfit":
    "MusicBrainz 已没有此发行版本，或此专辑中没有它的任何曲目。重新查找可能会找到另一个。",
  "mb.unreachable": "MusicBrainz 没有响应，请稍后重试。",
  "mb.moved": "此专辑在此期间已更改，现在显示的是最新状态。",
  "mb.kinds": "比对的对象",
  "mb.kind.albums": "专辑",
  "mb.kind.artists": "艺人",
  "mb.state.accepted": "已接受",
  "mb.artists.detail":
    "艺人不会被自动接受：两支乐队可能同名。接受之前，请先查看用来区分同名艺人的信息。",
  "mb.artists.empty": "这里没有艺人。",
  "mb.artists.more": "更多艺人",
  "mb.artists.evidence": {
    one: "{count} 张已匹配的专辑署名此艺人",
    other: "{count} 张已匹配的专辑署名此艺人",
  },
  "mb.artists.byName": "仅凭名称找到",
  "mb.artists.open": "在 MusicBrainz 上查看“{name}”",
  "mb.artists.acceptCredited": "接受有专辑佐证的艺人",
  "mb.artists.confirmAcceptCredited": {
    one: "确认：接受 {count} 位艺人",
    other: "确认：接受 {count} 位艺人",
  },
  "mb.artists.unfit": "MusicBrainz 已没有此艺人。重新查找可能会找到另一位。",
  "mb.artists.moved":
    "此艺人在此期间已更改，现在显示的是最新状态。如果其文件已更改，请重新查找。",
  "mb.artists.batchMoved":
    "专辑可佐证的艺人在此期间已发生变化。请核对数量后再次确认。",
};
