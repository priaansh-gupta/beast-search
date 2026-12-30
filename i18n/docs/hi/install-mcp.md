# Beast Search MCP इंस्टॉल करना (`bs install` / `bs install-mcp`)

`bs install` (उपनाम `bs install-mcp`) 12 तक समर्थित AI IDEs और CLIs को अपने-आप पहचानता है, मौजूदा कॉन्फ़िग फ़ाइलों का `.bak` बैकअप बनाता है, और अन्य MCP सर्वरों को छेड़े बिना नेटिव `bs` बाइनरी को एटॉमिक रूप से रजिस्टर करता है। इंटरैक्टिव 3-स्टेप विज़ार्ड के लिए बिना फ्लैग के चलाएं, या स्क्रिप्टेड सेटअप के लिए `--client`, `--mode`, `--tools`, `--dry-run`, या `-y` पास करें।

## भाग 1 — मार्केटिंग ओवरव्यू

हर कोडिंग असिस्टेंट के लिए अलग-अलग JSON या TOML फ़ाइल ढूँढकर MCP सर्वर जोड़ना, यह याद रखना कि रूट कुंजी `mcpServers`, `servers`, `context_servers` है या `mcp`, और Windows के `.cmd`/`.bat` शिम झंझट से बचना थकाऊ होता है। एक गलत कॉमा पूरे एडिटर के MCP कॉन्फ़िग को तोड़ सकता है।

`bs install` 12 तक AI IDEs और CLIs को ऑटो-डिटेक्ट करता है, `.bak` बैकअप लेता है, और नेटिव `bs` बाइनरी (`26.647 MiB`, `54.16 ms` वार्म स्टार्टअप) को सुरक्षित रूप से रजिस्टर करता है। आप इंटरैक्टिव विज़ार्ड चला सकते हैं, `--dry-run` से प्रीव्यू देख सकते हैं, या `-y `bs_run`` के साथ न्यूनतम कॉन्टेक्स्ट ओवरहेड (`1,022` RPC अक्षर, `full` की तुलना में `-96.3%`) में सेटअप पूरा कर सकते हैं।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    A["bs install (CLI)"] --> B["resolve_native_binary_path"]
    B --> C{"इंटरैक्टिव TTY और बिना फ्लैग?"}
    C -- हाँ --> D["3-स्टेप विज़ार्ड (mode -> tools -> clients)"]
    C -- नहीं --> E["detect_clients या --client"]
    D --> F["बैकअप (*.bak)"]
    E --> F
    F --> G{"क्लाइंट प्रारूप"}
    G -- "Antigravity" --> H["प्लगइन डायरेक्टरी (बिना agents/ के)"]
    G -- "Codex" --> I["TOML [mcp_servers.beast-search]"]
    G -- "VS Code / Zed / OpenCode" --> J["JSON (servers / context_servers / mcp)"]
<!-- sanitize:comparison-start -->
    G -- "Claude / Cursor / Gemini / Windsurf / Cline" --> K["JSON (mcpServers)"]
<!-- sanitize:comparison-end -->
    H --> L["atomic_write_utf8"]
    I --> L
    J --> L
    K --> L
```

### CLI सिंटैक्स और फ्लैग्स

```text
bs install [OPTIONS]
bs install-mcp [OPTIONS]
```

| फ्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `--client <CLIENT>` | ऑटो-डिटेक्ट | किसी एक क्लाइंट को टारगेट करें: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`. |
| `--dry-run` | `false` | कोई फ़ाइल बदले बिना प्रस्तावित परिवर्तन दिखाएं। |
| `-y`, `--yes` | `false` | प्रॉम्प्ट छोड़कर सभी डिटेक्टेड क्लाइंट्स कॉन्फ़िगर करें। |
| `--mode <MODE>` | `lean` | MCP मोड: `lean`, `discover`, `full`, या `custom`. |
| `--tools <LIST>` | कोई नहीं | कॉमा-सेपरेटेड टूल्स सूची (`bs_run` (1-tool MCP, `53` actions) स्वतः लागू होता है)। |

### सुरक्षा और ज़ीरो-की सीमाएं

- **एटॉमिक राइट्स व बैकअप:** टेम्प फ़ाइल लिखकर `sync_all()` और Windows रीनेम रिट्राइ (`10..200ms`) करता है; हर मौजूदा फ़ाइल का `.bak` बनाता है।
- **सख्त JSON पार्सिंग:** खराब JSON फ़ाइल को ओवरराइट करने के बजाय स्पष्ट त्रुटि देता है।
- **ज़ीरो API की व नेटवर्क:** इंस्टॉलेशन पूरी तरह लोकल है और अन्य MCP सर्वरों को नहीं बदलता।

[डॉक्स इंडेक्स](README.md) · [मुख्य पृष्ठ](../../../docs/README.md)
