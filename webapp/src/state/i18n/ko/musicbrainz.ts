// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "파일에 없는 장르와 최초 발매일을 각 앨범과 일치하는 발매본에서 채웁니다. 파일은 절대 변경되지 않으며, 태그가 항상 우선합니다.",
  "mb.givesCredits":
    "발매본의 곡과 짝지어진 트랙에는 MusicBrainz에 있는 크레딧도 추가되어 속성에 표시됩니다.",
  "mb.givesCovers":
    "커버가 없는 앨범에는 Cover Art Archive에 해당 발매본(없으면 발매 그룹)의 앞면 커버가 있으면 그것이 추가됩니다. 파일에서 커버가 발견되면 항상 그것으로 바뀝니다.",
  "mb.notYours": "채울 내용은 이 라이브러리의 소유자나 관리자만 결정합니다.",
  "mb.enrol": "이 라이브러리를 MusicBrainz와 비교",
  "mb.enrolDetail":
    "각 앨범의 제목과 아티스트를 musicbrainz.org로 1초에 한 번씩 보냅니다. 사용자나 감상 내용에 관한 정보는 보내지 않습니다.",
  "mb.unavailable":
    "이 서버에서는 꺼져 있습니다. 관리자가 WAVEFLOW_MUSICBRAINZ로 허용할 수 있습니다.",
  "mb.fillsNothing":
    "이 서버는 장르도 날짜도 커버도 크레딧도 채우지 않습니다. 지금은 앨범을 수락해도 바뀌는 것이 없습니다.",
  "mb.autoApply": "이 서버는 확실한 일치를 스스로 적용합니다.",
  "mb.filters": "일치 결과",
  "mb.state.confident": "확실함",
  "mb.state.pending": "확인 필요",
  "mb.state.applied": "적용됨",
  "mb.state.rejected": "거부됨",
  "mb.state.no_match": "결과 없음",
  "mb.reason.noLongerConfident":
    "앨범이 바뀌어 이 발매본과 더 이상 확실히 일치하지 않습니다.",
  "mb.reason.datedEarlier":
    "파일의 연도가 이 음반의 발매보다 앞섭니다. 제목이 같은 다른 음반일 수 있습니다.",
  "mb.status.accepting": {
    one: "수락한 앨범 {count}장을 적용할 차례입니다.",
    other: "수락한 앨범 {count}장을 적용할 차례입니다.",
  },
  "mb.status.running": "비교 중: {total}장 중 {done}장.",
  "mb.status.unreachable":
    "MusicBrainz가 응답하지 않았습니다. 나머지는 나중에 요청합니다.",
  "mb.status.asked": "요청했습니다. 진행 중인 스캔이 없으면 시작합니다.",
  "mb.status.left": {
    one: "아직 비교하지 않은 앨범이 {count}장 있습니다.",
    other: "아직 비교하지 않은 앨범이 {count}장 있습니다.",
  },
  "mb.status.done": {
    one: "앨범 {count}장을 비교했습니다.",
    other: "앨범 {count}장을 비교했습니다.",
  },
  "mb.run": "지금 비교",
  "mb.acceptAll": "모두 수락",
  "mb.confirmAcceptAll": {
    one: "확인: 앨범 {count}장 수락",
    other: "확인: 앨범 {count}장 수락",
  },
  "mb.empty": "여기에는 앨범이 없습니다.",
  "mb.more": "앨범 더 보기",
  "mb.tracks": { one: "{count}곡", other: "{count}곡" },
  "mb.paired": {
    one: "{count}곡 중 {paired}곡 일치",
    other: "{count}곡 중 {paired}곡 일치",
  },
  "mb.openRelease": "MusicBrainz에서 “{title}” 보기",
  "mb.gave": "없는 항목을 채우는 내용: {facts}",
  "mb.wouldGive": "없는 곳에 추가될 내용: {facts}",
  "mb.credits": "트랙 크레딧",
  "mb.givesNothing": "이 발매본에서 채울 것이 없습니다",
  "mb.score": "일치도 {score}",
  "mb.namedByFiles": "파일에 기록됨",
  "mb.nothingFound": "MusicBrainz에서 찾지 못했습니다",
  "mb.outdated": "비교한 뒤에 앨범이 바뀌었습니다.",
  "mb.accepting": "수락됨, 차례를 기다리는 중",
  "mb.accept": "수락",
  "mb.reject": "거부",
  "mb.undo": "되돌리기",
  "mb.retry": "다시 찾기",
  "mb.failed": "실패했습니다. 다시 시도하세요.",
  "mb.off": "이 서버 또는 이 라이브러리에서 MusicBrainz가 꺼져 있습니다.",
  "mb.unfit":
    "MusicBrainz에 이 발매본이 더 이상 없거나, 이 앨범에 해당하는 곡이 없습니다. 다시 찾으면 다른 발매본이 나올 수 있습니다.",
  "mb.unreachable":
    "MusicBrainz가 응답하지 않았습니다. 잠시 후 다시 시도하세요.",
  "mb.moved": "그동안 이 앨범이 바뀌었습니다. 현재 상태를 표시합니다.",
  "mb.kinds": "비교 대상",
  "mb.kind.albums": "앨범",
  "mb.kind.artists": "아티스트",
  "mb.state.accepted": "수락됨",
  "mb.artists.detail":
    "아티스트는 자동으로 수락되지 않습니다. 이름이 같은 밴드가 둘일 수 있기 때문입니다. 수락하기 전에 동명 아티스트와 구별되는 정보를 확인하세요.",
  "mb.artists.empty": "여기에는 아티스트가 없습니다.",
  "mb.artists.more": "아티스트 더 보기",
  "mb.artists.evidence": {
    one: "일치한 앨범 {count}장이 이 아티스트를 크레딧",
    other: "일치한 앨범 {count}장이 이 아티스트를 크레딧",
  },
  "mb.artists.byName": "이름만으로 찾음",
  "mb.artists.open": "MusicBrainz에서 “{name}” 보기",
  "mb.artists.acceptCredited": "앨범이 보증하는 아티스트 수락",
  "mb.artists.confirmAcceptCredited": {
    one: "확인: 아티스트 {count}명 수락",
    other: "확인: 아티스트 {count}명 수락",
  },
  "mb.artists.unfit":
    "MusicBrainz에 이 아티스트가 더 이상 없습니다. 다시 찾으면 다른 아티스트가 나올 수 있습니다.",
  "mb.artists.moved":
    "그동안 이 아티스트가 바뀌었습니다. 현재 상태를 표시합니다. 파일이 바뀌었다면 다시 찾아 주세요.",
  "mb.artists.batchMoved":
    "앨범이 뒷받침하는 아티스트가 그동안 바뀌었습니다. 수를 확인한 뒤 다시 확인해 주세요.",
};
