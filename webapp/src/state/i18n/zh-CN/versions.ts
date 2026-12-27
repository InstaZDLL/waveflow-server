// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "{count} 个版本", other: "{count} 个版本" },
  "versions.title": "版本",
  "versions.note":
    "同一录音存在于多个文件中。其中一个在所有列表里代表这首曲目；其余文件仍可通过各自的链接以及包含它们的播放列表播放。",
  "versions.standing": "显示中",
  "versions.pinned": "已固定",
  "versions.received": "已接收",
  "versions.filed": "在磁盘上",
  "versions.pin": "显示这一个",
  "versions.unpin": "取消固定",
  "versions.pinFailed": "无法保存所选项。",
  "versions.loadError": "无法加载版本。",
  "duplicates.total": {
    one: "{count} 首曲目有多个版本",
    other: "{count} 首曲目有多个版本",
  },
  "duplicates.nothing": "没有曲目有多个版本。",
  "duplicates.note":
    "每一组是存在于多个文件中的同一录音。固定某个版本后，所有列表都会显示它。这里只能删除服务器接收的文件，不能删除放在磁盘上的文件，也不能删除曲目的最后一个版本。",
  "duplicates.notYours": "只有音乐库的所有者和管理者可以查看其重复项。",
  "duplicates.exact": "字节相同",
  "duplicates.more": "显示更多",
  "duplicates.delete": "删除文件",
  "duplicates.confirmTitle": "删除此文件？",
  "duplicates.confirmBody":
    "文件及其曲目将被删除，且无法恢复。再次发送同一文件会成为一首新曲目。",
  "duplicates.cost":
    "将随之删除（涵盖所有账户）：{list}。它们不会转移到保留的版本上。",
  "duplicates.cost.favorites": {
    one: "{count} 个收藏",
    other: "{count} 个收藏",
  },
  "duplicates.cost.ratings": { one: "{count} 个评分", other: "{count} 个评分" },
  "duplicates.cost.playlists": {
    one: "{count} 个播放列表条目",
    other: "{count} 个播放列表条目",
  },
  "duplicates.costNone": "此版本上没有任何设置：没有收藏、评分或播放列表条目。",
  "duplicates.blocked.last": "这是该曲目的唯一版本，无法在此删除。",
  "duplicates.blocked.upload": "同一文件正在上传。请在上传结束后重试。",
  "duplicates.blocked.expired":
    "同一文件的一次上传已过期。删除时会先清理它，若无法清理则拒绝删除。",
  "duplicates.blocked.publishing":
    "有工作节点正在发布此文件。请在其完成后重试。",
  "duplicates.confirm": "删除",
  "duplicates.deleted": "已删除。",
  "duplicates.took": "一并删除：{list}。",
  "duplicates.deletedPending":
    "曲目已删除。磁盘尚未释放该文件；服务器会自行重试。",
  "duplicates.deletedLeft":
    "曲目已删除。该文件已不属于服务器可以移除的文件，将保留在磁盘上。",
  "duplicates.refused":
    "未删除：音乐库正在扫描、这是最后一个版本，或文件正在使用中。请稍后重试。",
  "duplicates.unavailable": "磁盘没有响应。未删除任何内容；请重试。",
  "duplicates.gone":
    "此文件已无法在此删除：它已不存在，或已不是服务器接收的那个文件。",
  "duplicates.failed": "无法删除该文件。",
  "duplicates.previewFailed": "无法读取删除将带走的内容。",
};
