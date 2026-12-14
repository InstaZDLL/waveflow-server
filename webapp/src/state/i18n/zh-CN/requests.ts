// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "我的请求",
  "requests.detail": "你向此服务器请求的唱片，以及每个请求的进展。",
  "requests.section": "音乐库里没有？",
  "requests.sectionDetail":
    "按标题在 MusicBrainz 上查找唱片（可加上艺人以缩小范围），并向音乐库请求它没有的唱片。",
  "requests.look": "在 MusicBrainz 上查找",
  "requests.recordTitle": "唱片标题",
  "requests.recordArtist": "艺人（可选）",
  "requests.setAside": {
    one: "有 {count} 张看起来音乐库已有，未列出。",
    other: "有 {count} 张看起来音乐库已有，未列出。",
  },
  "requests.showAll": "仍然列出",
  "requests.libraryUnread":
    "无法确认音乐库已有的内容，因此没有排除任何唱片。再次查找即可确认。",
  "requests.looking": "正在询问 MusicBrainz…",
  "requests.lookFailed": "现在无法询问 MusicBrainz。请稍后再试。",
  "requests.nothingElse":
    "对于此搜索，MusicBrainz 没有列出音乐库中尚无的内容。",
  "requests.offline": "现在没有 worker 在线：请求会等到有 worker 在线为止。",
  "requests.ask": "请求",
  "requests.dialogTitle": "请求 {title}",
  "requests.note": "给决定者的留言",
  "requests.noteHint": "可选。例如你想要的版本。",
  "requests.send": "发送请求",
  "requests.mine": "查看我的请求",
  "requests.error.off": "此音乐库不再接受请求。",
  "requests.error.already": "你已经请求过这张唱片。",
  "requests.error.limit":
    "你在此音乐库中进行中的请求已达上限。请等待部分请求结束，或撤回一个。",
  "requests.error.failed": "无法发送请求。",
  "requests.error.unanswered":
    "服务器未及时响应，请求可能已被接收。再次发送前请先查看你的请求。",
  "requests.state.pending": "等待批准",
  "requests.state.queued": "已批准，等待 worker",
  "requests.state.claimed": "正在获取",
  "requests.state.delivering": "正在交付",
  "requests.state.publishing": "正在添加到音乐库",
  "requests.state.succeeded": "已添加到音乐库",
  "requests.state.notFound": "未找到",
  "requests.state.failed": "失败",
  "requests.state.refused": "已拒绝",
  "requests.state.cancelled": "已取消",
  "requests.state.expired": "已放弃",
  "requests.state.merged": "已并入另一个请求",
  "requests.state.withdrawn": "已撤回",
  "requests.none": "你还没有请求任何内容。",
  "requests.search": "搜索唱片",
  "requests.withdraw": "撤回",
  "requests.withdrawFailed": "无法撤回请求。",
  "requests.inLibrary": "在 {library} 中",
  "requests.yourNote": "你的留言：{note}",
};
