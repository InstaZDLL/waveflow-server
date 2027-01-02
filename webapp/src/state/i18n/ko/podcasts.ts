// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail": "이 서버가 모든 계정을 위해 구독하는 프로그램",
  "podcasts.off":
    "이 서버에서는 팟캐스트가 꺼져 있어요. 이전에 받아 둔 내용은 계속 볼 수 있지만 새로 가져오지는 않아요.",
  "podcasts.url": "피드 주소",
  "podcasts.shared":
    "모든 계정에 공개돼요. 이 서버의 누구나 프로그램을 보고 서버가 내려받은 에피소드를 재생할 수 있어요. 피드 주소는 관리자만 볼 수 있어요.",
  "podcasts.subscribe": "구독",
  "podcasts.refresh": "모든 피드 새로고침",
  "podcasts.refreshing": "피드를 다시 가져오는 중이에요.",
  "podcasts.reload": "다시 불러오기",
  "podcasts.empty": "아직 팟캐스트가 없어요.",
  "podcasts.emptyDetail":
    "관리자가 여기에서 프로그램의 피드를 구독하면 서버가 에피소드를 내려받고, 이 서버의 모든 계정에서 들을 수 있어요.",
  "podcasts.addFirst": "첫 팟캐스트 추가",
  "podcasts.channels": "프로그램",
  "podcasts.showing": "{title}의 에피소드를 표시하고 있어요.",
  "podcasts.noEpisodes": "이 피드에는 에피소드가 없어요.",
  "podcasts.episodes": {
    one: "에피소드 {count}개",
    other: "에피소드 {count}개",
  },
  "podcasts.failed": "마지막 가져오기 실패: {reason}",
  "podcasts.open": "에피소드",
  "podcasts.hide": "숨기기",
  "podcasts.unsubscribe": "구독 취소",
  "podcasts.actions": "{name} 작업",
  "podcasts.download": "다운로드",
  "podcasts.play": "{title} 재생",
  "podcasts.pause": "{title} 일시 정지",
  "podcasts.resumeAt": "{time}부터 이어서 재생",
  "podcasts.left": "{time} 남음",
  "podcasts.finished": "다 들음",
  "podcasts.status.new": "다운로드 안 됨",
  "podcasts.status.downloading": "다운로드 중",
  "podcasts.status.waiting": "다운로드 대기 중",
  "podcasts.status.downloadingPart": "다운로드 중 · {progress}",
  "podcasts.status.completed": "재생 가능",
  "podcasts.status.error": "다운로드 실패",
  "podcasts.status.deleted": "삭제됨",
  "podcasts.conflict": "이 서버는 이미 그 피드를 구독하고 있어요.",
  "podcasts.refused":
    "피드를 가져오거나 읽을 수 없어요. 또는 이 서버가 접근할 수 없는 주소예요.",
  "podcasts.subscribeError": "피드를 추가할 수 없어요.",
  "podcasts.mutationError": "실패했어요. 다시 시도하세요.",
  "podcasts.playbackError": "이 에피소드를 재생할 수 없어요.",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "다운로드 제거",
  "podcasts.download.share":
    "내 다운로드가 {limit} 중 {used}를 사용하고 있어요.",
  "podcasts.download.held": "내 다운로드가 {used}를 사용하고 있어요.",
  "podcasts.download.accountFull":
    "내 다운로드가 한 계정에 허용된 공간을 모두 차지하고 있어요. 공간을 만들려면 하나를 제거하세요.",
  "podcasts.download.listenersFull":
    "이 서버에는 다운로드할 공간이 더 이상 없어요. 다운로드가 제거되면 공간이 다시 생겨요.",
  "podcasts.download.busy":
    "다운로드를 기다리는 에피소드가 너무 많아요. 잠시 후 다시 시도하세요.",
  "podcasts.download.hourSpent":
    "한 시간에 허용된 만큼 다운로드를 요청했어요. 나중에 다시 시도하세요.",
  "podcasts.download.gone": "이 에피소드는 더 이상 다운로드할 수 없어요.",
  "podcasts.download.notRemoved":
    "지금은 다운로드를 제거할 수 없었어요. 다시 시도하세요.",
  "podcasts.download.noCopy":
    "이 에피소드에는 제거할 다운로드가 더 이상 없어요.",
  "podcasts.error.shareExceeded": "다운로드에 남은 공간에 들어가지 않았어요",
  // The directory (RFC-034).
  "podcasts.discover": "둘러보기",
  "podcasts.discover.browse": "디렉터리에서 프로그램 찾기",
  "podcasts.discover.chart": "인기 프로그램: {country}",
  "podcasts.discover.resultsFor": "“{term}” 검색 결과",
  "podcasts.discover.detail":
    "Apple Podcasts 디렉터리에서 가져옵니다. 디렉터리에 묻는 것은 이 서버이며, 브라우저가 아닙니다.",
  "podcasts.discover.search": "프로그램 검색",
  "podcasts.discover.find": "검색",
  "podcasts.discover.genre": "장르",
  "podcasts.discover.allGenres": "모든 장르",
  "podcasts.discover.backToChart": "순위로 돌아가기",
  "podcasts.discover.shared":
    "구독하면 이 서버의 모든 사람에게 프로그램이 추가됩니다.",
  "podcasts.discover.listener":
    "에피소드는 관리자가 다운로드한 뒤에 재생할 수 있습니다.",
  "podcasts.discover.added":
    "이제 이 서버가 모든 계정을 위해 {title}을(를) 팔로우합니다.",
  "podcasts.discover.loading": "디렉터리에 묻는 중…",
  "podcasts.discover.none": "프로그램을 찾지 못했습니다.",
  "podcasts.discover.results": "디렉터리의 프로그램",
  "podcasts.discover.explicit": "수위 높음",
  "podcasts.discover.open": "열기",
  "podcasts.discover.openNamed": "{title} 열기",
  "podcasts.discover.subscribeTo": "{title} 구독",
  "podcasts.discover.subscribing": "구독 중…",
  "podcasts.discover.retry": "다시 시도",
  "podcasts.discover.busy":
    "디렉터리 요청이 너무 많습니다. 잠시 후 다시 시도하세요.",
  "podcasts.discover.hourSpent":
    "이번 시간에는 팟캐스트를 더 추가할 수 없습니다. 나중에 다시 시도하세요.",
  "podcasts.discover.full":
    "팟캐스트 목록이 가득 찼습니다. 관리자가 먼저 하나를 제거해야 합니다.",
  "podcasts.discover.accountFull":
    "한 계정이 추가할 수 있는 만큼 추가했습니다.",
  "podcasts.discover.changed":
    "추가하는 동안 프로그램의 피드가 바뀌었습니다. 다시 시도하세요.",
  "podcasts.discover.gone": "디렉터리에 이 프로그램이 더 이상 없습니다.",
  "podcasts.discover.unreached": "디렉터리가 응답하지 않았습니다.",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "예술",
  "podcasts.genre.comedy": "코미디",
  "podcasts.genre.education": "교육",
  "podcasts.genre.kids": "어린이 및 가족",
  "podcasts.genre.tvFilm": "TV 및 영화",
  "podcasts.genre.music": "음악",
  "podcasts.genre.religion": "종교 및 영성",
  "podcasts.genre.technology": "기술",
  "podcasts.genre.business": "비즈니스",
  "podcasts.genre.society": "사회 및 문화",
  "podcasts.genre.fiction": "픽션",
  "podcasts.genre.history": "역사",
  "podcasts.genre.trueCrime": "범죄 실화",
  "podcasts.genre.news": "뉴스",
  "podcasts.genre.leisure": "여가",
  "podcasts.genre.government": "정부",
  "podcasts.genre.health": "건강 및 피트니스",
  "podcasts.genre.science": "과학",
  "podcasts.genre.sports": "스포츠",
};
