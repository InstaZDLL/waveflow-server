// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": { one: "버전 {count}개", other: "버전 {count}개" },
  "versions.title": "버전",
  "versions.note":
    "같은 녹음이 여러 파일에 있습니다. 그중 하나가 목록에 표시되는 트랙을 대표하며, 나머지는 각자의 링크와 그 파일이 담긴 재생목록에서 계속 재생할 수 있습니다.",
  "versions.standing": "표시됨",
  "versions.pinned": "고정됨",
  "versions.received": "수신됨",
  "versions.filed": "디스크에 있음",
  "versions.pin": "이 버전 표시",
  "versions.unpin": "고정 해제",
  "versions.pinFailed": "선택을 저장하지 못했습니다.",
  "versions.loadError": "버전을 불러오지 못했습니다.",
  "duplicates.total": {
    one: "여러 버전이 있는 트랙 {count}개",
    other: "여러 버전이 있는 트랙 {count}개",
  },
  "duplicates.nothing": "여러 버전이 있는 트랙이 없습니다.",
  "duplicates.note":
    "각 그룹은 여러 파일에 들어 있는 하나의 녹음입니다. 버전을 고정하면 모든 목록에 그 버전이 표시됩니다. 여기에서는 서버가 수신한 파일만 삭제할 수 있으며, 디스크에 직접 둔 파일이나 트랙의 마지막 버전은 삭제할 수 없습니다.",
  "duplicates.notYours":
    "라이브러리의 소유자와 관리자만 중복 항목을 볼 수 있습니다.",
  "duplicates.exact": "동일한 바이트",
  "duplicates.more": "더 보기",
  "duplicates.delete": "파일 삭제",
  "duplicates.confirmTitle": "이 파일을 삭제할까요?",
  "duplicates.confirmBody":
    "파일과 해당 트랙이 삭제되며 복원되지 않습니다. 같은 파일을 다시 보내면 새 트랙이 됩니다.",
  "duplicates.cost":
    "모든 계정에 걸쳐 함께 삭제되는 항목: {list}. 남는 버전으로 옮겨지지 않습니다.",
  "duplicates.cost.favorites": {
    one: "즐겨찾기 {count}개",
    other: "즐겨찾기 {count}개",
  },
  "duplicates.cost.ratings": { one: "평점 {count}개", other: "평점 {count}개" },
  "duplicates.cost.playlists": {
    one: "재생목록 항목 {count}개",
    other: "재생목록 항목 {count}개",
  },
  "duplicates.costNone":
    "이 버전에는 설정된 것이 없습니다. 즐겨찾기도, 평점도, 재생목록 항목도 없습니다.",
  "duplicates.blocked.last":
    "이 트랙의 유일한 버전입니다. 여기에서는 삭제할 수 없습니다.",
  "duplicates.blocked.upload":
    "같은 파일의 업로드가 진행 중입니다. 끝난 뒤 다시 시도하세요.",
  "duplicates.blocked.expired":
    "같은 파일의 업로드가 만료되었습니다. 삭제할 때 먼저 정리하며, 정리하지 못하면 삭제가 거부됩니다.",
  "duplicates.blocked.publishing":
    "워커가 이 파일을 게시하고 있습니다. 끝난 뒤 다시 시도하세요.",
  "duplicates.confirm": "삭제",
  "duplicates.deleted": "삭제했습니다.",
  "duplicates.took": "함께 삭제된 항목: {list}.",
  "duplicates.deletedPending":
    "트랙이 삭제되었습니다. 디스크가 아직 파일을 놓아주지 않았습니다. 서버가 자동으로 다시 시도합니다.",
  "duplicates.deletedLeft":
    "트랙이 삭제되었습니다. 서버는 이 파일을 다시 시도하지 않습니다. 파일이 디스크에 남아 있을 수 있습니다.",
  "duplicates.refused":
    "삭제되지 않았습니다: 라이브러리를 스캔 중이거나, 마지막 버전이거나, 파일이 사용 중입니다. 잠시 후 다시 시도하세요.",
  "duplicates.unavailable":
    "디스크가 응답하지 않았습니다. 아무것도 삭제되지 않았습니다. 다시 시도하세요.",
  "duplicates.gone":
    "이 파일은 더 이상 여기에서 삭제할 수 없습니다. 사라졌거나, 서버가 수신한 파일이 아니게 되었습니다.",
  "duplicates.failed": "파일을 삭제하지 못했습니다.",
  "duplicates.previewFailed": "삭제로 함께 사라질 항목을 읽지 못했습니다.",
};
