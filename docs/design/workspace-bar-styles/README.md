# Workspace bar styles

The first round of the Workspace bar redesign: three designers (Claude Opus, GPT through Codex, Gemini through Antigravity) each drew a Minimal and a Riced bar for every layout Nimble ships (Nimble, Strip, Card, Islands, Pill and Rail). Fable scored each design from 0 to 10 in six categories, aiming for 9.5 in every one, over three rounds of revisions.

- `BRIEF.md`: the brief and the sample content.
- `RATING.md`: how the designs were scored.
- `codex/`, `gemini/`, `opus/`: one interactive page per designer. Open `index.html` in a browser. Each design has a real-size close-up, a desktop scene, Workspace switching and a spec.
- `review-r1.md` to `review-r3.md` in each folder: Fable's scores and fixes for each round.

## Final scores

| Designer | Designs at 9.5 or more in every category |
| --- | --- |
| Codex | 12 of 12 |
| Gemini | 8 of 12 |
| Opus | 8 of 12 |

After its round 3 review, three CSS fixes that Fable tested in that review were applied to the Opus page: the Nimble tab on phones, the rail front-app tile that moved on every switch, and Verdant's close-up height. They have not been scored again.

The best two Minimal and two Riced designs from each designer became the themes in `../workspace-bar-themes/`.
