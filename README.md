# Image Converter

[한국어](README.md) | [English](README.en.md)

명령줄에서 이미지를 WebP, JPEG, PNG 형식 사이에서 변환합니다. macOS, Linux, Windows에서 `npx` 명령 한 줄로 실행됩니다.

## 쓰는 법

```bash
# ./images 안의 이미지를 모두 WebP로 바꿔 각 원본 옆에 저장
npx @philipseo/image-converter ./images

# 파일 하나를 품질 90의 JPEG로 바꾸기
npx @philipseo/image-converter ./cat.png -f jpg -q 90

# 하위 폴더의 이미지까지 바꿔 ./converted에 폴더 구조 그대로 저장
npx @philipseo/image-converter ./images -r -o ./converted
```

경로를 주지 않으면 현재 디렉터리의 이미지를 바꿉니다. 실행은 `Done: 12 converted, 1 skipped, 0 failed` 같은 요약으로 끝납니다.

## 옵션

| 옵션              | 설명                                                                       | 예시                              |
| ----------------- | -------------------------------------------------------------------------- | --------------------------------- |
| `-f, --format`    | 출력 형식: `webp`, `jpg`, `png`. `jpeg`는 `jpg`와 같습니다(기본값: `webp`) | `-f png`                          |
| `-q, --quality`   | 0–100(기본값: `80`). [품질](#품질) 참고                                    | `-q 90`                           |
| `-o, --out-dir`   | 결과를 이 디렉터리에 저장(기본값: 각 원본 옆)                              | `-o ./converted`                  |
| `-r, --recursive` | 하위 디렉터리의 이미지도 바꾸기                                            | `-r`                              |
| `-j, --jobs`      | 한 번에 바꿀 이미지 수(기본값: CPU 수, 최대 4)                             | `-j 2`                            |
| `-p, --path`      | 위치 인자로 주는 경로와 같음                                               | `-p ./images` 또는 `-p ./cat.jpg` |
| `-h, --help`      | 사용법 보기                                                                |                                   |
| `-V, --version`   | 버전 보기                                                                  |                                   |

## 하는 일

- 확장자로 `.jpg`, `.jpeg`, `.png`, `.webp` 파일을 읽습니다. 이미 출력 형식인 파일은 그대로 둡니다.
- 파일을 덮어쓰지 않습니다. 결과 파일이 이미 있으면 그 원본을 건너뜁니다. 두 원본이 같은 결과 파일을 만들게 되면(`a.jpg`와 `a.png`) 경로 이름 순으로 앞선 것만 바꾸고 나머지는 건너뜁니다. 건너뛴 원본은 건너뜀으로 셉니다.
- `-o`와 `-r`을 함께 쓰면 결과도 원본의 하위 폴더 구조를 따릅니다. `images/sub/a.jpg`는 `converted/sub/a.webp`가 됩니다. `-r`은 디렉터리를 가리키는 링크를 따라가지 않습니다.
- JPEG 원본은 EXIF 방향 정보대로 돌려서, 사진이 바로 선 채로 나옵니다.
- 투명도가 없는 JPEG로 바꿀 때는 투명한 부분을 흰색으로 채웁니다.
- JPEG·PNG 원본의 색 프로필(ICC)은 출력 색과 맞을 때 유지합니다. WebP 원본의 색 프로필과 EXIF·XMP 같은 다른 메타데이터는 옮기지 않습니다.
- 파일 하나라도 실패하면 종료 코드 1, 옵션이 잘못되면 종료 코드 2로 끝납니다.

### 품질

| 출력 | `-q`가 정하는 것                                                        |
| ---- | ----------------------------------------------------------------------- |
| WebP | 손실 압축 품질. 높을수록 화질이 좋고 파일이 큽니다.                     |
| JPEG | 품질. 높을수록 화질이 좋고 파일이 큽니다.                               |
| PNG  | 압축 강도. 항상 무손실입니다: 0–30 빠르게, 31–80 기본, 81–100 가장 작게 |

## 지원 환경

macOS(Apple silicon·Intel), Linux(x64·arm64, Alpine 포함), Windows(x64)의 Node.js 22 이상에서 실행됩니다. npm 패키지에 환경마다 실행 파일이 들어 있습니다. 0.1.0은 Node.js 18 이상에서도 설치됩니다.

## 개발

커밋할 때 스테이징한 Rust 파일에 `rustfmt`를 돌리고, 스테이징한 비밀값은 [gitleaks](https://github.com/gitleaks/gitleaks)로 막습니다. [Lefthook](https://lefthook.dev)과 gitleaks는 컴퓨터마다 한 번, 훅은 clone마다 한 번 설치합니다.

```bash
npm install -g lefthook@2.3.1
brew install gitleaks
lefthook install
```

## 릴리스

1. PR에서 `Cargo.toml`과 `package.json`의 버전을 새 버전으로 바꾸고 `cargo check`를 실행해 `Cargo.lock`을 갱신합니다.
2. merge한 뒤 `main`에서 **Release** workflow를 실행합니다(`gh workflow run release.yml --ref main`). 모든 환경용으로 빌드·시험하고, npm에 게시한 다음, `v<version>` 태그와 GitHub 릴리스를 만듭니다.
3. 중간 단계가 실패하면 같은 실행에서 실패한 job만 다시 돌립니다. 같은 커밋의 버전이 npm에 이미 있으면 다시 돌린 실행은 게시를 건너뜁니다. 다른 커밋을 릴리스하려면 버전을 다시 올립니다.

## 라이선스

[MIT](LICENSE)
