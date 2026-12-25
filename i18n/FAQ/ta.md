# Beast Search (`bs`) அடிக்கடி கேட்கப்படும் கேள்விகள் (FAQ)

Beast Search (`bs`) `v0.4.0` ஐப் பயன்படுத்தும் மேம்பாட்டாளர்கள், குழுக்கள் மற்றும் AI ஏஜெண்டுகளுக்கான நேரடி, பதில்-முதல் குறிப்பு.

திரும்பிச் செல்ல: [README.md](../../README.md) · [ஆவணக் குறியீடு](../../docs/README.md) · [அம்சங்கள்](../../FEATURES.md) · [செயல்திறன் அளவீடுகள்](../../BENCHMARKS.md) · [நிறுவல்](../../INSTALLATION.md)

---

## 1. நிறுவல் & இயக்கச் சூழல்

### `npx`, `npm`, `cargo`, அல்லது Docker மூலம் Beast Search (`bs`) ஐ எவ்வாறு நிறுவுவது?

உடனடியாக இயக்கி ஊடாடும் `bs install` வழிகாட்டியைத் திறக்க `npx @priaansh-gupta/beast-search` (Node.js 18+) ஐ இயக்கவும். `npm install -g @priaansh-gupta/beast-search` மூலம் உலகளாவிய அளவில் நிறுவலாம், `cargo install bs-cli` (Rust 1.98+) மூலம் மூலத்தில் இருந்து உருவாக்கலாம், GitHub Releases இல் இருந்து காப்பகத்தைப் பதிவிறக்கலாம் அல்லது `ghcr.io/priaansh-gupta/beast-search:latest` ஐ இயக்கலாம். பார்க்க: [INSTALLATION.md](../../INSTALLATION.md).

### இயக்க நேரத்தில் `bs` க்கு Python, Node.js, Deno, Docker, அல்லது Chromium தேவையா?

இல்லை. தொகுக்கப்பட்ட `bs` பைனரி தனித்து இயங்கும்; Python, Node.js, Deno, Docker, அல்லது headless Chromium தேவையில்லை. இது BoringSSL TLS பின்பற்றல் மற்றும் தனிமைப்படுத்தப்பட்ட ஆஃப்லைன் QuickJS-NG சாண்ட்பாக்ஸைப் பயன்படுத்துகிறது.

### `bs` வெளியீட்டு பைனரியின் அளவு என்ன, தொடக்க வேகம் எவ்வளவு?

ஸ்ட்ரிப் செய்யப்பட்ட Fat-LTO `bs.exe` (`v0.4.0`) வெளியீட்டு பைனரி `27.774 MiB` (`29,123,072` பைட்டுகள்) அளவு கொண்டது. சராசரி தொடக்க நேரம் (warm startup) `93.57 ms` (`bs --version`, `86.45` முதல் `130.43 ms` வரை 5 இயக்கங்கள்).

### `bs install` எந்த AI குறியீட்டு IDEகள் மற்றும் MCP கிளையண்டுகளைத் தானாகக் கட்டமைக்கிறது?

`bs install` Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline, மற்றும் Zed ஆகியவற்றைக் கண்டறிந்து கட்டமைக்கிறது. உங்கள் கணினியில் கண்டறியப்பட்ட கிளையண்டுகளை மட்டுமே பட்டியலிடும்.

### `bs install --dry-run` மூலம் IDE கட்டமைப்பு மாற்றங்களை எவ்வாறு முன்னோட்டமிடுவது?

எந்தக் கோப்பையும் எழுதாமல் சேர்க்கப்படும் அல்லது புதுப்பிக்கப்படும் MCP கட்டமைப்புகளைக் காண `bs install --dry-run` (அல்லது `bs install-mcp --dry-run`) ஐ இயக்கவும். சரிபார்த்த பின் `bs install` ஐ இயக்கிப் பயன்படுத்தவும்.

### மற்ற MCP சேவையகங்களை மாற்றாமல் `bs` ஐ எவ்வாறு நீக்குவது?

`bs uninstall` (அல்லது `bs uninstall-mcp`) ஐ இயக்கவும். இது மற்ற MCP சேவையகங்களையும் கருத்துகளையும் அப்படியே விட்டுவிட்டு `beast-search` பதிவை மட்டும் நீக்கும்.

### `bs mcp` க்கான சிறிய read-only GHCR கொள்கலனை எவ்வாறு இயக்குவது?

`docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` ஐ இயக்கவும். அனைத்து 43 கருவிகளையும் தேட `--mode discover` ஐச் சேர்க்கவும்.

### `bs update --check` மூலம் புதுப்பிப்புகளை எவ்வாறு சரிபார்த்து நிறுவுவது?

பைனரியை மாற்றாமல் சமீபத்திய GitHub Release பதிப்பைச் சரிபார்க்க `bs update --check` ஐ இயக்கவும். புதுப்பிக்க `bs update` ஐ இயக்கவும்.

---

## 2. API விசை இல்லாத உறுதிமொழி & விருப்பத்தேர்வு BYOK

### எந்த Beast Search கட்டளைகள் API விசைகள் இல்லாமல் முற்றிலும் இலவசமாக இயங்கும்?

முக்கிய இணையத் தேடல், stealth fetch, பிரித்தெடுத்தல், ஊர்ந்துசெல்லல், வரைபடம், 4-நிலை ஆழமான ஆராய்ச்சி, `Shopping & Coupons` (`bs shop`, `bs deals`), திறன் பாதுகாப்பு ஸ்கேனிங், `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), மேம்பாட்டாளர் ஆவணங்கள், தொகுப்புப் பாதிப்பு ஸ்கேன்கள், `Papers, Books & Patents` (சட்டப்பூர்வ OA), தரவுத்தொகுப்புகள், `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 செய்தி ஊட்டங்கள், `Media, Music & Sound`, `Fonts & Colors`, வடிவமைப்பு விவரக்குறிப்புகள், `SEO`/`GEO`/`AEO`/`a11y` தணிக்கைகள் மற்றும் read-only உள்ளூர் கோப்பு நுண்ணறிவு அனைத்தும் API விசைகள் இல்லாமல் இயங்கும்.

### விருப்பத்தேர்வு BYOK டோக்கன்கள் எப்போது தேவைப்படும்?

முக்கியத் தேடலுக்கு BYOK டோக்கன்கள் ஒருபோதும் தேவையில்லை. கடுமையான சமூகத் தளங்களில் (X, LinkedIn, Instagram, TikTok, Reddit OAuth) அல்லது வணிக ஊடக வழங்குநர்களில் (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) கூடுதல் அணுகல் தேவைப்பட்டால் மட்டுமே அவை பயன்படும்.

### அரட்டையில் ஒட்டாமல் விருப்பத்தேர்வு விசைகளைப் பாதுகாப்பாக வழங்குவது எப்படி?

`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables` அல்லது உள்ளூர் சூழல் மாறிகள் மூலம் வழங்கவும். API விசைகள், குக்கீகள் அல்லது OTPகளை LLM அரட்டையில் ஒருபோதும் ஒட்ட வேண்டாம்.

### MCP கட்டமைப்பில் விருப்பத்தேர்வு `${VAR}` டோக்கன் அமைக்கப்படாவிட்டால் என்ன ஆகும்?

அமைக்கப்படாத `${...}` வார்ப்புருக்கள் பாதுகாப்பாகப் புறக்கணிக்கப்படும்; Beast Search தானாகவே அநாமதேய/விசையற்ற பயன்முறைக்கு மாறும்.

### `bs` பிழைத்திருத்தப் பதிவுகளில் ரகசியங்களை மறைக்குமா?

ஆம். அனைத்து டோக்கன்கள், API விசைகள் மற்றும் குக்கீ மதிப்புகள் `Debug` பதிவுகளில் `[REDACTED]` என மறைக்கப்படுகின்றன.

### `bs` எனது தனிப்பட்ட உலாவி சுயவிவரத்தைப் படிக்குமா அல்லது மாற்றுமா?

இல்லை. Beast Search ஒருபோதும் உலாவி குக்கீ சேமிப்பகங்களைப் படிப்பதில்லை அல்லது தனிப்பட்ட உலாவிகளை இயக்குவதில்லை.

### தனிப்பயன் `sources/` overlays மற்றும் OPML 2.0 இறக்குமதி எவ்வாறு செயல்படுகின்றன?

மறுதொகுப்பு இல்லாமல் தனிப்பயன் பதிவுகள், RSS ஊட்டங்கள், வேலை வாய்ப்புத் தளங்கள் மற்றும் முதலீட்டாளர்/சமூகக் கோப்பகங்களைச் சேர்க்க **14 fail-safe `sources/` overlays** மற்றும் `bs news` இல் **OPML 2.0** இறக்குமதி ஆதரிக்கப்படுகின்றன. பார்க்க: [docs/sources.md](../../docs/sources.md).

---

## 3. MCP பயன்முறைகள், சூழல் வரம்புகள் & `ErrorEnvelope`

### `lean`, `discover`, `full`, மற்றும் `custom` MCP பயன்முறைகளுக்கு இடையே உள்ள வேறுபாடு என்ன?

- `--mode lean` *(இயல்புநிலை)*: மிகக் குறைந்த சூழல் பயன்பாட்டிற்காக `search` மற்றும் `fetch`.
- `--mode discover`: அனைத்து **45** கருவிகளுக்கும் `search_tools` மற்றும் `call_tool` மெட்டா-ரூட்டர்.
- `--mode full`: அனைத்து **45** கருவிகளையும் நேரடியாக வழங்குகிறது (சுருக்க `--compact-schemas` சேர்க்கலாம்).
- `--mode custom --tools <பட்டியல்>`: நீங்கள் தேர்வு செய்யும் கருவிகளை மட்டும் வழங்குகிறது.

### `discover` பயன்முறை எத்தனை கருவிகள் மற்றும் எழுத்துகளைப் பயன்படுத்துகிறது?

`discover` `2` கருவிகளுக்கு `1,022` RPC எழுத்துகளைப் (`941` JSON, `~235` டோக்கன்கள்) பயன்படுத்துகிறது — இது `full` (`43` கருவிகள், `25,680` RPC எழுத்துகள், `~6,400` டோக்கன்கள்) ஐ விட **`-96.3%`** குறைவு. `lean` `2` கருவிகளும் `1,033` RPC எழுத்துகளும் (`~247` டோக்கன்கள்) பயன்படுத்துகிறது.

### `discover` பயன்முறை Turn 0 இல் MCP கருவிச் சுமையை எவ்வாறு தடுக்கிறது?

43 நீண்ட JSON திட்டங்களை ஒவ்வொரு உரையாடலிலும் செலுத்துவதற்குப் பதிலாக `search_tools` மற்றும் `call_tool` ஐ மட்டுமே விளம்பரப்படுத்தி, தேவைப்படும்போது மட்டும் கருவியைப் பெற்று இயக்குகிறது.

### `bs mcp --mode full --compact-schemas` எப்போது பயன்படுத்த வேண்டும்?

மெட்டா-ரூட்டரைப் பயன்படுத்த முடியாத கிளையண்டுகளில் அனைத்து 43 கருவிகளையும் பாதி டோக்கன் செலவில் காண `--mode full --compact-schemas` (`12,952` RPC எழுத்துகள், `~3,218` டோக்கன்கள், **`-49.7%`**) ஐப் பயன்படுத்தவும்.

### `--mode custom` மூலம் குறிப்பிட்ட கருவிகளை மட்டும் இயக்குவது எப்படி?

CLI இல் `--mode custom --tools search,fetch,docs,pkg,research` என வழங்கவும் அல்லது `config.toml` இல் `mcp_mode = "custom"` மற்றும் `enabled_tools = [...]` என அமைக்கவும்.

### Bearer அங்கீகாரத்துடன் Streamable HTTP இல் `bs mcp` ஐ எவ்வாறு இயக்குவது?

`BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` ஐ இயக்கவும். இது `1 MiB` அளவு வரம்பு, `120` கோரிக்கை/`60` நொடி வீத வரம்பு, `Host`/`Origin` சோதனைகள் மற்றும் Bearer அங்கீகாரத்தை அமல்படுத்துகிறது.

### MCP பதில் சூழல் வரம்பை மீறினால் என்ன ஆகும்?

பெரிய வெளியீடுகள் உள்ளூர் spill கோப்பில் (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) சேமிக்கப்பட்டு `[Truncated — Full output saved: <path>]` என்ற குறிப்பு வழங்கப்படும்.

### `ErrorEnvelope` என்றால் என்ன, ஏஜெண்டுகள் எவ்வாறு தானாகச் சரிசெய்கின்றன?

கருவி தோல்வியடையும்போது `isError: true` உடன் `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, மற்றும் `hint` கொண்ட `ErrorEnvelope` திரும்பக் கிடைக்கும்; இதன் மூலம் ஏஜெண்டுகள் அடுத்த முயற்சியில் எளிதாகச் சரிசெய்யலாம்.

### `--text-only`, `--max-chars`, `--budget-tokens`, மற்றும் `--wrap-untrusted` எவ்வாறு டோக்கன்களைச் சேமிக்கின்றன?

இவை அனைத்து CLI/MCP கட்டளைகளிலும் வடிவமைப்புச் சுமையைக் குறைத்து, UTF-8 பாதுகாப்பான சுருக்கத்தைச் செய்து, prompt injection ஐத் தடுக்கின்றன.

---

## 4. இணையத் தேடல் & பாட்-பாதுகாக்கப்பட்ட தளங்களைப் பெறுதல்

### `bs search` எந்தத் தேடுபொறிகளை இணைத்து RRF (`k=60`) மூலம் தரவரிசைப்படுத்துகிறது?

DuckDuckGo (மற்றும் Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia மற்றும் விருப்பத்தேர்வு `BS_SEARXNG_URL` ஆகியவற்றை இணைத்து Reciprocal Rank Fusion (`k=60`) மூலம் தரவரிசைப்படுத்துகிறது.

### `bs bench --search` இல் நேரடித் தேடல் துல்லியம் என்ன?

சரிபார்க்கப்பட்ட `v0.4.0` இயக்கத்தில் **`29 / 30` (`96.67%`)** வினவல்கள் தேர்ச்சி பெற்றன (`0.7565 s` இடைநிலை, `1.3159 s` p95, `20.57 MiB` RSS).

### `BS_SEARXNG_URL` மூலம் எனது சொந்த SearXNG சேவையகத்தை இணைக்க முடியுமா?

ஆம். `BS_SEARXNG_URL=http://127.0.0.1:8888` என அமைத்தால் போதும்; Docker கட்டாயமில்லை.

### Headless Chromium இல்லாமல் `bs fetch` TLS/HTTP2 கைரேகையை எவ்வாறு கையாளுகிறது?

BoringSSL TLS/HTTP2 கிளையண்ட் சுயவிவரங்களைப் (`--preset`) பயன்படுத்தி, நூற்றுக்கணக்கான மெகாபைட் Chromium நினைவகச் செலவின்றி நவீன உலாவி கைகுலுக்கலை மேற்கொள்கிறது.

### `bs bench --bots` இல் எந்த பாட்-பாதுகாப்பு வழங்குநர்கள் தேர்ச்சி பெற்றனர்?

`v0.4.0` இல் **`44 / 61` (`72.13%`)** தளங்கள் தேர்ச்சி பெற்றன (`1.4579 s` இடைநிலை, `5.1848 s` p95, `41.42 MiB` RSS). விவரம்: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### `bs fetch` எவ்வாறு Anubis PoW மற்றும் இலகுரக JS சவால்களை ஆஃப்லைனில் தீர்க்கிறது?

`bs-challenge` இல் உள்ள pure-Rust SHA-256 PoW தீர்வி (`pow_challenge.rs`) மற்றும் தனிமைப்படுத்தப்பட்ட ஆஃப்லைன் QuickJS-NG (`16 MiB` heap, `256 KiB` stack, `5 s` நேரம்) மூலம் தீர்க்கிறது.

### `bs fetch --preset` எவ்வாறு சுத்தமான Markdown ஐப் பிரித்தெடுக்கிறது?

வேகமான pure-Rust HTML பாகுபடுத்தல் (`bs_5000`: சராசரியாக `1.1084 ms`, Python ஐ விட `34.0×` வேகம்), CSS தேர்வு நீக்கம் மற்றும் `@eN` குறிப்புகளை ஆதரிக்கிறது.

### `bs crawl` (`redb`) மற்றும் `bs map` எவ்வாறு கட்டுப்பாடற்ற ஊர்ந்துசெல்லலைத் தவிர்க்கின்றன?

`redb` வட்டு சேமிப்பு, `AutoThrottle`, மற்றும் RFC 9309 `robots.txt` விதிகளால் நினைவகம் நிலையாக இருக்கும். `bs map` `/llms.txt`, `/robots.txt` மற்றும் XML sitemapகளைப் பயன்படுத்துகிறது.

### SSRF பாதுகாப்பு, DNS பின்னிங் மற்றும் திசைதிருப்பல் சரிபார்ப்பு எவ்வாறு செயல்படுகின்றன?

HTTP(S) அல்லாத திட்டங்கள், `localhost`, தனியார் IP முகவரிகளைத் தடுத்து, சரிபார்க்கப்பட்ட IPகளைப் பின் செய்து ஒவ்வொரு திசைதிருப்பலையும் (`MAX_REDIRECTS = 5`) மறுபரிசீலனை செய்கிறது.

---

## 5. ஆழமான ஆராய்ச்சி & 4-நிலை ரூட்டர்

### LLM API இன்றி `bs research` எவ்வாறு 4-நிலை ஆராய்ச்சியை நடத்துகிறது?

(1) நோக்க வகைப்பாடு & திட்டமிடல், (2) பல ஆதார இணைத் தேடல், (3) நகல் நீக்கம், தரவரிசை மற்றும் 2-hop இணைப்பு விரிவாக்கம், (4) `[1]..[N]` மேற்கோள்களுடன் ஆதாரத் தொகுப்பு ஆகிய 4 நிலைகளில் pure-Rust இல் இயங்குகிறது.

### `ResearchIntent` மற்றும் `FreshnessWindow` (`24h..5y`) என்றால் என்ன?

வினவலின் வகையைப் பொறுத்து தரவரிசையையும், `24h` முதல் `5y` வரையிலான காலப் புதுமை வளைவையும் சரிசெய்கிறது.

### `score_with_confidence` எவ்வாறு நம்பிக்கை மதிப்பெண்ணைக் கணக்கிடுகிறது?

RRF (`k=60`), பல டொமைன் உறுதிப்படுத்தல், BM25F + `q-log` தொடர்பு மற்றும் டொமைன் நம்பகத்தன்மையை இணைக்கிறது.

### `bs search-batch` அல்லது `bs batch` DAGகளை எப்போது பயன்படுத்த வேண்டும்?

தனிப்பட்ட வினவிகளுக்கு `bs search-batch` ஐயும், `$prev.<id>` உடன் `32` சார்ந்த DAG படிகளுக்கு `bs batch` ஐயும் பயன்படுத்தவும்.

---

## 6. விருப்பத்தேர்வு உள்ளூர் AI Sidecars (`Vision, OCR & Embeddings`)

### `bs` பைனரியில் ஏதேனும் AI மாடல்கள் இணைக்கப்பட்டுள்ளனவா?

இல்லை. **பூஜ்ஜிய மாடல் எடைகள்**; இயல்புநிலையாக `local_ai.tier` என்பது `off` ஆக உள்ளது.

### `bs` AI sidecars இல்லாமல் 100% செயல்படுமா?

ஆம். தேடல், fetch, 4-நிலை ஆராய்ச்சி, ஷாப்பிங்/சலுகைகள், YouTube `--list-tracks`, உள்ளூர் கோப்பு நுண்ணறிவு, தணிக்கைகள் மற்றும் அனைத்து 45 MCP கருவிகளும் pure-Rust இல் முழுமையாக இயங்கும்.

### அனைத்து 14 crateகளும் `#![forbid(unsafe_code)]` ஆ?

ஆம். எந்த C FFI பிணைப்பும் `unsafe {` தொகுதியும் இல்லை.

---

## 7. திறன் பாதுகாப்பு & விநியோகச் சங்கிலி பின்னிங்

### `bs skill-search` எந்த அச்சுறுத்தல்களைக் குறியீட்டை இயக்காமல் கண்டறிகிறது?

prompt injection (`PI-001..003`), Unicode smuggling (`UNI-001..004`), secret exfiltration (`EXFIL-001..003`), ஆபத்தான shell/eval (`EXEC-001..005`), MCP tool poisoning (`MCP-001..004`), typosquatting, மற்றும் SPDX உரிமச் சிக்கல்கள் (`SUP-001..003`).

### `--pin` மற்றும் `--verify-pin` எவ்வாறு பாதுகாக்கின்றன?

`SKILL.md`, ஸ்கிரிப்டுகள் மற்றும் MCP `tools/list` JSON இன் SHA-256 பதிவை எடுத்து, மாற்றங்கள் மற்றும் schema விலகல்களைக் கண்டறிகிறது. பார்க்க: [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. வேலைவாய்ப்புகள் & தொழில் நுண்ணறிவு

### `bs jobs` எவ்வாறு விசையன்றி 533 நிறுவனங்களின் 10 ATS APIகளைத் தேடுகிறது?

Greenhouse, Lever, Ashby போன்ற 10 ATS தளங்களில் பொது JSON முனைகளை இணையாக அழைக்கிறது. 8 நேரடி remote ஊட்டங்கள் மற்றும் 109 பிராந்தியத் தளங்களையும் உள்ளடக்கியது. பார்க்க: [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`)

### `bs hunter` இல் எத்தனை கையொப்பங்கள் மற்றும் தொழில்நுட்பக் கைரேகைகள் உள்ளன?

**480 பயனர்பெயர் கையொப்பங்கள்** மற்றும் **60 Wappalyzer-இணக்கமான தொழில்நுட்பக் கைரேகைகள்**, மேலும் passive CT, soft-404 வடிகட்டுதல், favicon hash, IANA RDAP, மற்றும் TweetFeed v1 IOC. பார்க்க: [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps`, மற்றும் `Papers, Books & Patents`

- **`bs academia`**: `uni`, `scholarships` (`.ics` ஏற்றுமதி), `tests`, `exchanges`, மற்றும் `visa` (10 அதிகாரப்பூர்வ மாணவர் விசா போர்டல்கள்). பார்க்க: [docs/academia.md](../../docs/academia.md).
- **`bs visas --country <ISO2>`**: 8 விசா வகைகளில் **15 அதிகாரப்பூர்வ அரசு போர்டல்கள்**, போலி-எதிர்ப்பு டொமைன் பாதுகாப்புடன். பார்க்க: [docs/visas.md](../../docs/visas.md).
- **`bs papers` & `bs books`**: arXiv, OpenAlex, Semantic Scholar, Europe PMC, Open Library, Internet Archive, DOAB, Gutendex ஆகியவற்றில் சட்டப்பூர்வ Open Access மட்டுமே.
- **`bs maps --preset`**: OpenStreetMap Nominatim மற்றும் Overpass (விசையற்றது). பார்க்க: [docs/maps.md](../../docs/maps.md).

---

## 11. `Startups, Investors & Grants`, ஷாப்பிங் & சலுகைகள்

- **`bs startups --mode`**: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`.
- **`bs investors`**: SEC EDGAR `Form D`/`Form C`, `Form ADV` (`110 ms` வீதக் கட்டுப்பாடு) மற்றும் திறந்த முதலீட்டாளர் கோப்பகங்கள்.
- **`bs sponsors`**: OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD, ProPublica 990.
- **`bs free`**: டெவலப்பர் இலவச அடுக்குகள் மற்றும் கிளவுட் கிரெடிட்கள் (`--stack`, `--compare`).
- **`bs shop`**: Open Food/Products/Beauty/Pet Food Facts, Open Prices, Frankfurter FX (`24h` TTL). பார்க்க: [docs/shop.md](../../docs/shop.md).
- **`bs deals`**: CheapShark, OzBargain, DealNews, Reddit; SEO கூப்பன் பண்ணைகளைத் தடுத்து `VerifiedStatus` வழங்குகிறது. பார்க்க: [docs/deals.md](../../docs/deals.md).

---

## 12. செய்திகள், `Media, Music & Sound`, மற்றும் `Events & Communities`

- **`bs news`**: **32 நாடுகளில்** இருந்து **258** சரிபார்க்கப்பட்ட RSS/Atom ஊட்டங்கள், OPML 2.0 இறக்குமதி மற்றும் Forex Factory நாட்காட்டி.
- **`bs media`**: Wikimedia Commons, Openverse, NASA, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG), Poly Haven CC0.
- **`bs music`**: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio, மற்றும் `--kind sfx` உரிம எச்சரிக்கைகள்.
- **`bs communities`**: Reddit, Discord, Threads, WhatsApp Channels, Facebook Groups, Lemmy, Matrix, Slack (Turnstile/உள்நுழைவு சுவர்களை மீறாது).
- **`bs youtube --list-tracks`**: வீடியோ பதிவிறக்கமின்றி அனைத்து மொழி துணைத் தலைப்புகளையும் பட்டியலிடுகிறது.

---

## 13. சமூகத் தளங்கள் & BYOK தனியுரிமை

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, மற்றும் `bs tiktok` பொதுத் தரவைத் தேடுகின்றன. உள்நுழைவுச் சுவர்கள் இருப்பின் எச்சரிக்கையுடன் பகுதி முடிவுகளைக் காட்டும். `--cookie-file` அல்லது `--cdp-url` தனிப்பட்ட உலாவி சுயவிவரங்களை ஒருபோதும் படிக்காது. இந்தியாவில் TikTok ISP தடையை நேர்மையாகக் கண்டறிந்து பொதுத் தேடல் துணுக்குகளுக்கு மாறும்.

---

## 14. `Git Intelligence`, ஆவணங்கள், தொகுப்புகள், வடிவமைப்பு & தணிக்கை

- **`bs git --arch` / `--advise`**: Personalized PageRank (`alpha=0.85`, `25` சுழற்சிகள்) வரைபடம் மற்றும் ADR/Mermaid அறிக்கை.
- **`bs docs --llms` / `--diff` / `--stackoverflow`**: `docs.rs`, MDN, PyPI, npm, Go, RFC, Stack Exchange.
- **`bs pkg --upgrade-plan`**: **12 பதிவுகள்**, **9 manifest குடும்பங்கள்**, OSV, SPDX, typosquatting, SBOM.
- **`bs design`**: `DESIGN.md` பிரித்தெடுத்தல், `--lint`, `--export dtcg|css|tailwind`, `--breakpoints`.
- **`bs ui`**: **156 UI நூலகங்கள்**, **50 தீம்கள்**, **23 CRO கட்டமைப்புகள்**.
- **`bs fonts --fontsource`**: **113 தேர்ந்தெடுக்கப்பட்ட** மற்றும் **`1,700+`** Fontsource எழுத்துருக்கள்.
- **`bs colors`**: `32 MiB` பாதுகாப்பான `--from-image`, WCAG/APCA `--combos`, மற்றும் `--shadcn`.
- **`bs audit`**: **125+** SEO/GEO/AEO விதிகள், `--keywords` மற்றும் `--a11y`.

---

## 15. உள்ளூர் கோப்பு நுண்ணறிவு & AI அமர்வு தேடல்

`bs local` **100% read-only** மற்றும் MCP இல் fail-closed ஆகும் (`features.local.enabled = false`). `.git`, `.ssh`, `.env*`, மற்றும் சான்று கோப்புகள் நிரந்தரமாகத் தடுக்கப்படுகின்றன. `--props`, `--list-archive`, `--duplicates`, `--all-drives`, `--scan` மற்றும் 9 AI கருவிகளுக்கான `--sessions` ஆகியவற்றை ஆதரிக்கிறது. பார்க்க: [docs/local.md](../../docs/local.md).

---

## 16. உரிமம், SDKகள் & சிக்கல் தீர்வு

- **உரிமம்:** **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)); வணிக இரட்டை உரிமம்: [CLA.md](../../CLA.md). `CC BY 4.0` குறிப்புகள்: [NOTICE](../../NOTICE).
- **SDKகள்:** Rust (`crates/bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`).
- **பாதுகாப்பு:** அனைத்து **14** crateகளும் `#![forbid(unsafe_code)]`, `0` `unsafe {` தொகுதிகள், `918` தேர்ச்சி / `0` தோல்வி, `0` CVE.
- **சிக்கல் தீர்வு:** `bs config show` மற்றும் `bs bench --smoke` ஐ இயக்கவும்.

---

## 17. மற்ற Open-Source தீர்வுகளுடன் ஒப்பீடு

- **Firecrawl:** Cloud API/Docker vs. `27.774 MiB` உள்ளூர் Rust பைனரி (`AGPL-3.0-only`).
- **Tavily / Exa / Perplexity:** API விசை சார்ந்த சேவைகள் vs. விசையற்ற RRF (`k=60`) மற்றும் 4-நிலை pure-Rust ஆராய்ச்சி ரூட்டர்.
- **Crawl4AI / Playwright:** Python/Node + Chromium vs. BoringSSL TLS + QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** Docker/Python vs. ஒற்றை பைனரி + விருப்பத்தேர்வு `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** தனித்தனி கருவிகள் vs. `bs hunter` (`480` கையொப்பங்கள், `60` Wappalyzer).
- **DataForSEO / Ahrefs:** கட்டண backlink தரவுத்தளம் vs. இலவச 4-சமிக்ஞை `bs audit --keywords`.
- **Snyk Agent Scan / SkillSpector:** வணிக ஸ்கேனர்கள் vs. உள்ளமைக்கப்பட்ட `bs skill-search` (`0..=100`, `--pin`).
