// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "내 음악을 내 방식대로",
  "login.heroTitle": "어둠이 내리면 보관함이 깨어나요.",
  "login.heroDetail": "프라이빗 스트리밍, 하나의 카탈로그, 모든 화면에서.",
  "login.server": "WaveFlow 서버",
  "login.createAdmin": "관리자 만들기",
  "login.welcome": "다시 오신 것을 환영해요",
  "login.setupDetail": "새 서버예요. 첫 번째 관리자 계정을 만드세요.",
  "login.setupToken": "설정 토큰",
  "login.setupTokenHint":
    "서버가 데이터 디렉터리의 setup-token 파일에 토큰을 기록했고, 서버 로그에 그 경로가 나와 있어요. WAVEFLOW_SETUP_TOKEN을 설정했다면 그 값을 입력하세요.",
  "login.setupTokenError":
    "설정 토큰이 올바르지 않아요. setup-token 파일에서 다시 복사하세요.",
  "login.username": "사용자 이름",
  "login.password": "비밀번호",
  "login.setupError":
    "설정하지 못했어요. 올바른 사용자 이름과 12자 이상의 비밀번호를 사용하세요.",
  "login.error": "사용자 이름 또는 비밀번호가 올바르지 않아요.",
  "login.originError":
    "이 서버는 {origin}에서의 로그인을 허용하지 않아요. WAVEFLOW_PUBLIC_URL에 설정된 주소로 열거나 해당 설정을 수정하세요.",
  "login.wait": "잠시만 기다려 주세요…",
  "login.create": "만들고 로그인",
  "login.signIn": "로그인",
  "login.offline": {
    one: "이 브라우저에 저장된 {count}곡 듣기",
    other: "이 브라우저에 저장된 {count}곡 듣기",
  },
  "login.setupTokenDocker":
    "Docker Compose에서는 서버가 생성한 토큰을 이 명령으로 확인할 수 있어요. WAVEFLOW_SETUP_TOKEN으로 설정한 값은 이 파일에 없어요:",
  "login.oidcButton": "{name}(으)로 로그인",
  "login.oidcOr": "또는 비밀번호로",
  "login.oidcElsewhere":
    "{name} 로그인은 Home Assistant 안이 아니라 서버 주소에서 해요.",
  "login.oidcStartError":
    "{name}에 연결할 수 없어요. 다시 시도하거나 비밀번호로 로그인하세요.",
  "oidc.working": "로그인하는 중…",
  "oidc.failed":
    "로그인이 완료되지 않았어요. 로그인 페이지에서 다시 시작하세요.",
  "oidc.cancelled": "ID 공급자에서 로그인이 거부되었어요.",
  "oidc.unavailable":
    "ID 공급자에 연결할 수 없어요. 나중에 다시 시도하거나 비밀번호로 로그인하세요.",
  "oidc.notAllowed":
    "내 ID가 이 서버에서 허용된 그룹에 속해 있지 않아요. 관리자에게 문의하세요.",
  "oidc.accountUnavailable":
    "이 서버에는 내 ID와 연결된 계정이 없고 새로 만들 수도 없었어요. 관리자에게 문의하세요.",
  "login.oidcSetupButton": "{name}(으)로 설정",
  "oidc.setupClosed":
    "그 사이에 이 서버가 설정되어 아무것도 만들어지지 않았습니다. 대신 로그인하세요.",
  "oidc.back": "로그인으로 돌아가기",
};
