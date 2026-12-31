// Folders, filing and uploads.
import type { TranslationValue } from "..";
import type { folders as en } from "../en/folders";

export const folders: Record<keyof typeof en, TranslationValue> = {
  "folders.count": {
    one: "此音乐库中已创建 {count} 个文件夹",
    other: "此音乐库中已创建 {count} 个文件夹",
  },
  "folders.where": "文件夹路径",
  "folders.subfolders": "文件夹",
  "folders.noLibrary": "此账户没有可用的音乐库。",
  "folders.none": "此音乐库中还没有创建文件夹。",
  "folders.system": "由 WaveFlow 维护",
  "folders.systemNote":
    "“待整理”收纳所有不在任何文件夹中的曲目。它由 WaveFlow 自行维护：不计入上方的文件夹，也不能重命名、移动或删除。",
  "filed.unfiled": "待整理",
  "filed.automatic": "自动",
  "filed.topLevel": "顶层",
  "filed.here": "当前位置",
  "filed.destinations": "可选文件夹",
  "filed.loadError": "无法加载文件夹。",
  "filed.moveFailed": "移动失败，请重试。",
  "filed.moveTrack": "将“{title}”移到文件夹",
  "filed.moveFolder": "移动“{name}”",
  "filed.note":
    "这些文件夹只存在于 WaveFlow 中。把曲目归入这里不会移动任何文件。",
  "filed.newFolder": "新建文件夹",
  "filed.name": "文件夹名称",
  "filed.renameLabel": "新名称",
  "filed.create": "创建",
  "filed.save": "保存",
  "filed.cancel": "取消",
  "filed.rename": "重命名",
  "filed.move": "移动…",
  "filed.delete": "删除",
  "filed.confirmDelete":
    "删除“{name}”及其子文件夹？其中的曲目会回到“待整理”，不会动到任何文件。",
  "filed.created": "已创建“{name}”。",
  "filed.renamed": "已重命名为“{name}”。",
  "filed.deleted": {
    one: "文件夹已删除：{count} 首曲目回到了“待整理”。",
    other: "文件夹已删除：{count} 首曲目回到了“待整理”。",
  },
  "filed.filed": {
    one: "已将 {count} 首曲目归入 {folder}。",
    other: "已将 {count} 首曲目归入 {folder}。",
  },
  "filed.folderMoved": "已移动“{name}”。",
  "filed.nameTaken": "这里已有同名文件夹。",
  "filed.refused":
    "无法将文件夹移到这里：请检查名称，以及文件夹层级或数量是否已达上限。",
  "filed.failed": "操作失败，请重试。",
  "filed.missing": "此文件夹已不存在。",
  "filed.empty": "此文件夹中还没有曲目。",
  "filed.allFiled": "所有曲目都已归类。",
  "filed.uploadHere": "上传到这里",
  "filed.unfiledNote":
    "所有尚未放入任何文件夹的曲目。此列表由 WaveFlow 自行维护：曲目一旦归类就会离开这里，列表本身不能重命名或删除。要归类曲目，打开它的菜单并选择“移到文件夹…”。",
  "filed.unfiledNoteReader":
    "所有尚未放入任何文件夹的曲目。此列表由 WaveFlow 自行维护：曲目一旦归类就会离开这里。",
  "fromDisk.action": "按磁盘文件夹归类",
  "fromDisk.explain":
    "WaveFlow 将重建你的音乐在磁盘上所在的文件夹，并把“待整理”中的曲目归入其中。",
  "fromDisk.noFile": "不会修改磁盘上的任何文件。",
  "fromDisk.kept": "已在文件夹中的曲目保持不动。",
  "fromDisk.again":
    "以后再次运行即可归类新曲目：已创建的文件夹会被重复使用，即使已重命名或移动。",
  "fromDisk.confirm": "归类曲目",
  "fromDisk.close": "关闭",
  "fromDisk.running": "正在归类…",
  "fromDisk.filed": {
    one: "已归类 {count} 首曲目。",
    other: "已归类 {count} 首曲目。",
  },
  "fromDisk.created": {
    one: "已创建 {count} 个文件夹。",
    other: "已创建 {count} 个文件夹。",
  },
  "fromDisk.leftAtRoot": {
    one: "位于音乐库根目录的 {count} 首曲目留在“待整理”中。",
    other: "位于音乐库根目录的 {count} 首曲目留在“待整理”中。",
  },
  "fromDisk.leftExcluded": {
    one: "{count} 首 Clips 文件夹中的曲目或接收的文件留在“待整理”中。",
    other: "{count} 首 Clips 文件夹中的曲目或接收的文件留在“待整理”中。",
  },
  "fromDisk.leftByLimit": {
    one: "已达到文件夹数量或深度上限，{count} 首曲目留在“待整理”中。",
    other: "已达到文件夹数量或深度上限，{count} 首曲目留在“待整理”中。",
  },
  "upload.into": "收到的文件会放入文件夹 {folder}。",
  "upload.doneUnfiled": "已添加到音乐库，位于“待整理”",
  "upload.folderMissing":
    "找不到此次上传的目标文件夹：收到的文件将放入“待整理”。",
  "upload.folderUnchecked":
    "无法确认此次上传的目标文件夹，因此暂不接收任何文件。",
  "upload.checkAgain": "重新检查",
  "upload.title": "上传到 {library}",
  "upload.detail":
    "每个文件都会先在你的浏览器中计算指纹，因此音乐库中已有的文件不会重复发送，中断的传输也会从停下的地方继续。",
  "upload.pick": "选择音频文件",
  "upload.formats": "音乐库可索引的格式：{extensions}",
  "upload.noLibrary": "请先选择一个音乐库。",
  "upload.notAllowed": "只有此音乐库的所有者或管理者才能向其中添加文件。",
  "upload.closed":
    "这个音乐库不接受文件。管理员可以在“管理 › 音乐库”中该音乐库的设置里开启上传。",
  "upload.waiting": "等待中",
  "upload.hashing": "计算指纹…",
  "upload.negotiating": "正在询问服务器…",
  "upload.uploading": "发送中…",
  "upload.committing": "正在添加到音乐库…",
  "upload.done": "已添加到音乐库",
  "upload.present": "已在音乐库中",
  "upload.refused": "已拒绝：{reason}",
  "upload.failed": "失败：{reason}",
  "upload.progress": "进度：{name}",
  "upload.reason.unsupportedFormat": "不是音乐库可索引的音频格式",
  "upload.reason.tooLarge": "超出服务器允许的大小",
  "upload.reason.quotaExceeded": "音乐库已没有剩余空间",
  "upload.reason.libraryClosed": "音乐库不接收文件",
  "upload.reason.tooManySessions": "已打开的传输过多，请稍后重试",
  "upload.reason.refusedFile": "收到的内容与文件不符，或不是音乐库能读取的音频",
  "upload.reason.unavailable": "服务器暂时无法接收，请重试",
  "upload.reason.network": "连接已断开",
  "upload.reason.notAllowed": "你已无权向此音乐库添加文件",
  "upload.reason.error": "出了点问题",
  "upload.reason.hashing": "此浏览器无法计算该文件的指纹",
  "selection.label": "已选歌曲",
  "selection.select": "选择“{title}”",
  "selection.count": {
    one: "已选 {count} 首",
    other: "已选 {count} 首",
  },
  "selection.all": "全选",
  "selection.none": "全不选",
  "selection.play": "播放",
  "selection.queue": "加入播放队列",
  "selection.move": "移到文件夹…",
  "selection.playlist": "添加到播放列表…",
  "selection.clear": "清除选择",
  "selection.moveTitle": {
    one: "将 {count} 首歌曲移到文件夹",
    other: "将 {count} 首歌曲移到文件夹",
  },
  "selection.moved": {
    one: "已移动 {count} 首歌曲。",
    other: "已移动 {count} 首歌曲。",
  },
  "selection.playlistTitle": {
    one: "将 {count} 首歌曲添加到播放列表",
    other: "将 {count} 首歌曲添加到播放列表",
  },
  "selection.added": {
    one: "已将 {count} 首歌曲添加到 {name}。",
    other: "已将 {count} 首歌曲添加到 {name}。",
  },
};
