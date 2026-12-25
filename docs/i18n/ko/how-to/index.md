---
title: "활용 가이드"
description: "Vox로 빌드하고 연합 지식 베이스를 관리하며 Vox Axis를 운영하기 위한 목표 지향 가이드 및 실용적인 레시피."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# 사용 방법 가이드

<!-- kb:summary -->
Vox 생태계 전반의 목표 지향적 레시피와 실용적인 사용법 가이드를 위한 중앙 디렉터리 역할을 합니다. 풀스택 애플리케이션 개발, MCP를 통한 AI 에이전트 통합, Federated Knowledge Base 및 자가 치유 OpenWiki 운영, Scientia 출판 스테이징, Vox Axis 데스크톱 워크벤치, 배포, MENS 학습을 아우르는 핵심 작업 중심 워크스루를 목록으로 정리합니다.
<!-- /kb:summary -->

애플리케이션 구축, 지식 베이스 관리 및 Vox 인프라 운영을 위한 문제 해결 중심의 레시피와 실용적인 하우투 가이드입니다.

## 지식 베이스, OpenWiki, 리서치 및 Axis 워크벤치
- [Vox Axis 데스크톱 워크벤치 및 Loquela 컨트롤](how-to-axis-workbench.md): 32개 Axis 뷰, 비모달 다중 포맷 문서 스튜디오, 메모리/리서치 영역, `VRBS ROMA` 및 `Alt+1..4` 컨트롤 탐색
- [Scientia 연구 결과 게시](how-to-scientia-publication.md): 7단계 `arXiv.org` 및 Zenodo 게시 번들 준비, 사전 점검, 이중 승인 및 스테이징
- [튜토리얼 — 심층 리서치 및 Scientia 출판](../tutorials/tut-deep-research-and-scientia.mdx): 통계적 아키타입으로 조사를 구성하고, `+1 Wave Refinement`를 조정하며, 결과를 출판합니다
- [튜토리얼 — 지식 베이스, 자가 치유 OpenWiki 및 Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): 저장소 연합(`vox repo`), 5계층 OpenWiki 허브 생성(`vox ci wiki-sync`) 및 Tier-1/Tier-2 자가 치유 실행

## 핵심 워크플로
- [첫 번째 풀스택 앱](first-full-stack-app.md): 엔드 투 엔드 Vox 애플리케이션 구축하기
- [AI 에이전트 및 MCP](how-to-ai-agents.md): MCP 도구와 AI 에이전트 구축 및 연결
- [데이터베이스 및 스토리지](how-to-database.md): Vox 데이터베이스 스키마 및 쿼리 구성
- [Vox 배포하기](how-to-deploy.md): 프로덕션 배포 패턴
- [테스트 및 통합](how-to-testing-integration.md): Vox 컴포넌트 및 워크플로 테스트

## 언어 및 개발 레시피
- [사용자 정의 타입 및 도메인 모델](how-to-custom-types.md): Vox에서 사용자 정의 구조체, 열거형 및 도메인 타입 정의
- [오류 처리](how-to-error-handling.md): Result 및 Option 패턴으로 실패 가능한 작업 처리
- [단위 테스트](how-to-unit-test.md): Vox 모듈의 단위 테스트 작성 및 실행
- [Actor 및 워크플로 확장](how-to-scale-actors.md): 상태 저장 Actor와 백그라운드 작업 확장
- [모듈 공유 및 게시](how-to-share.md): Vox 코드 및 컴포넌트 패키징 및 배포
- [OpenAPI 및 Python 클라이언트 생성](python-client-from-vox-openapi.md): Vox API 계약에서 Python 클라이언트 생성
- [임상 내보내기](clinical-export-from-vox-apps.md): Vox 애플리케이션에서 규정 준수 및 임상 감사 로그 내보내기
- [Axis 워크벤치 및 OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): OpenRouter로 엔드투엔드 멀티 에이전트 구동 실행
- [Axis 계정, 인증 릴레이 및 가명 텔레메트리 검증](axis-accounts-and-telemetry-live-verification.md): Google/GitHub PKCE, 이메일 인증 릴레이, 암호화된 동기화 및 `tsub_*` 텔레메트리 귀속 구성
- [macOS Metal에서 Mens 학습](how-to-train-mens-macos-metal.md): Apple Silicon Metal 가속을 사용하여 Mens 로컬 모델 학습
