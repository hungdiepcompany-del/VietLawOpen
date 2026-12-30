# VietLawOpen — eleven-document Hosting preview deployment receipt

Date: 2026-12-30. Owner explicitly selected the free, one-time preview-only deployment. Do not repeat or promote this deployment automatically.

## Exact release

- Source work commit: `39249fe5b49655046a006d0a0eaacdb2b4dc794b`, GitHub Actions push run [52704660915](https://github.com/hungdiepcompany-del/VietLawOpen/actions/runs/52704660915) **SUCCESS**. Source checkpoint [ND301-MOBILE-RELATION-UX](ND301-MOBILE-RELATION-UX.md).
- Private source archive `vietlaw-eleven-ux-preview.zip`, 187761 B, SHA-256 `ad4a8ee563440dc2fb53373b5731c03256b8c06beca5d372e698459e303ce878`. Exactly 22 static files plus isolated Hosting config and .firebaserc. No secrets, PDFs, original image assets or filled personal forms.
- Firebase project/site: `vietlawopen`, exact default Hosting site. Billing checks before and after: `billingEnabled: false`, `billingAccountName: ""`. Existing authenticated CLI, no credential transfer or changed billing. Official [preview channel docs](https://firebase.google.com/docs/hosting/test-preview-deploy) and [Hosting quotas](https://firebase.google.com/docs/hosting/usage-quotas-pricing).
- One previously absent channel `eleven-ux-39249fe`, [actual preview](https://vietlawopen--eleven-ux-39249fe-wtolnjda.web.app). Release `1798617157718000`, finalized Hosting version `739593fdb01f2e6f`, expires **2027-01-06 14:52 ICT** (2027-01-06T07:52:24.511470050Z).
- Live channel had no release before and after; unchanged update time 2026-12-30T04:07:27.468823733Z. Prior four-document release `1798610513331000` / version `3f8dda60896489b8` and earlier UI release `1798606434994000` / version `89a0a64da3f8073f` unchanged. No live deploy, no main or PR merge/update, no Worker, scheduler, AI or billing enablement.

## Destination verification

- All 22 public static HTTP responses returned 200 and matched exact archive bytes (total 927154 B); CSP same-origin scripts/styles/connect and X-Content-Type-Options nosniff verified on each. Index 517295 B SHA `bcfb4c082db53c04407a19a8decb2e75173fd242e0944a7ca10b1ff7a6cd2500`; NĐ301 110856 B SHA `49a7d1db8f02ae3d5e33a5e10cb93d099bfd62ad2a4c742891c3485b8bfd43af`.
- Actual public index fetched and verified by exact browser-search module in Node with the exact release and index digest: `giam tru gia canh` returned NQ110, `ho chu dem ten nguoi yeu cau` returned NĐ301 annex-p02 / source PDF page 2, `thoi diem ket thuc bac hoc pho thong` returned annex-p07 / page 7, exact annex PDF SHA checked for both.
- Exact downloaded HTML/CSS checked: 7 audience menus, mobile viewport/media rules, 32 NĐ301 main/annex sections, source-linked related-document panel (20 statements), TOC/annex navigation and 44px return target. These are markup/runtime content checks, not a physical mobile screenshot or browser interaction claim.
- 11 reviewed whole-source documents, 127 normalized text sections, 53 bounded directional source statements, current legal status remains Unknown and AI summary pending. No claim of current law, advice or working AI summary.

Stop after this preview; it is intentionally temporary. Source rights/access and current-status coverage gates remain documented in ND301-MOBILE-RELATION-UX. No automatic renew/redeploy, paid services, live promotion, or production operations.
