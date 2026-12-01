# Token estimation

All counting is local and offline (`tokensieve-tokenizer`). Each result carries an accuracy label and a method string that the UI shows.

| id | Accuracy | How |
|---|---|---|
| `openai-o200k` | **exact** | `o200k_base` BPE vocabulary bundled via `tiktoken-rs` (GPT-4o / o-series) |
| `openai-cl100k` | **exact** | `cl100k_base` (GPT-4 / GPT-3.5) |
| `claude` | approximate | cl100k_base as a proxy — Claude's tokenizer is not bundled |
| `gemini` | approximate | o200k_base as a proxy |
| `llama`, `qwen`, `deepseek` | approximate | cl100k_base as a proxy |
| `generic` | approximate | ⌈characters / 4⌉ (poor for code, CJK, Arabic) |

Approximate counts can differ from the real ones by tens of percent. Percent *reduction* is usually more stable than absolute counts, but that is not guaranteed. If a vocabulary fails to load, the result is downgraded to approximate and says so. Unknown ids fall back to `generic`.

## Image tokens (`tokensieve-image`)
Implemented from each provider's *published* rule, labelled `documented_formula`, never "exact":
- OpenAI high-detail: fit 2048², shortest side 768, `85 + 170 × tiles(512px)`.
- Claude: `width × height / 750` after downscaling the long edge to ≤1568.
- Gemini: ≤384 px per side = 258 tokens; otherwise 768-px tiles × 258.

These do not scale with pixel count (e.g. 2400×1600 and 1568×1045 both cost 1,105 OpenAI tokens). Newer models may use different rules; verify for yours.
