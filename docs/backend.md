# Backend (Rust)

Codice in `src-tauri/src/`. Il crate è `nook` (libreria `nook_lib`), con `main.rs` che chiama solo `run()`.

## Moduli

| File | Responsabilità |
| --- | --- |
| `lib.rs` | Stato dell'app (`App`), tutti i comandi Tauri, `run()` con setup e registrazione dei comandi |
| `engine.rs` | Installazione e ciclo di vita di `llama-server`: avvio, osservazione, arresto, log, ripiego senza visione |
| `hf.rs` | Ricerca e dettagli dei modelli su Hugging Face, stima di dimensione e compatibilità |
| `downloads.rs` | Download riprendibili, libreria locale, ricerca del proiettore di visione, cancellazione |
| `gguf.rs` | Lettura dell'intestazione GGUF e scelta automatica del contesto |
| `hardware.rs` | Rilevamento di CPU, RAM, GPU (DXGI) e calcolo della compatibilità di un file |
| `settings.rs` | `Settings`, lettura/scrittura JSON, persistenza delle conversazioni |
| `web.rs` | Strumenti web del modello: ricerca e lettura di pagine |
| `voice.rs` | Dettatura: installazione di whisper.cpp e trascrizione |

### `App` (stato condiviso)

```rust
struct App {
    http: reqwest::Client,        // timeout di connessione 15 s, user agent "nook/<versione>"
    data_dir: PathBuf,            // %LOCALAPPDATA%\app.llmlocal.desktop
    settings: Mutex<Settings>,
    hw: Hardware,                 // rilevato una volta all'avvio
    engine: Arc<Engine>,
    downloads: Arc<Downloads>,
}
```

### `gguf.rs`

Legge l'intestazione di un file GGUF (`read`): architettura, `context_length`, `block_count`, `embedding_length`, `head_count`, `head_count_kv`, `key_length`, `value_length`, più `pooling_type` (`Info::is_embedding`: modello di embedding se l'intestazione dichiara un pooling o l'architettura è BERT-like). `auto_ctx(path, ram_libera, dimensione_modello)` sceglie il contesto: il massimo del modello (tra 2048 e 262 144), ridotto in modo che la KV cache (f16) stia nella RAM libera meno il modello e 1,5 GB di margine, arrotondato a multipli di 256. Se l'intestazione non basta usa 8192 (o meno se il modello ne supporta meno). `launch` registra la scelta nei log del motore.

### `engine.rs`

- **Download del motore**: ogni zip è verificato contro il SHA-256 (`digest`) che GitHub pubblica per l'asset; senza digest o con hash diverso l'installazione fallisce e il file è cancellato. `random_key()` usa i numeri casuali del sistema operativo (`getrandom`). `launch` non avvia mai il server senza chiave.

- **Modelli di embedding**: se `gguf::read` riconosce un modello di embedding, `launch` aggiunge `--embeddings` a `llama-server` (registra la scelta nei log). In quella modalità `/v1/embeddings` risponde ma la chat no; per i modelli di testo il flag non viene mai usato, perché disattiverebbe le risposte.

- **`Status`** (serializzato verso l'interfaccia): `state` (`stopped | installing | loading | ready | error`), `model`, `port`, `api`, `key`, `error`, `caps`, `installed`, `progress`.
  - `progress`: durante `installing` sono i byte scaricati del motore; durante `loading` è (memoria occupata dal processo `llama-server`, dimensione del file del modello), letta ogni ~350 ms con `K32GetProcessMemoryInfo` (`report_load`) e mai oltre il 99% finché `/health` non risponde.
  - `api`: `true` se è esposta l'API pubblica; `key`: chiave che l'app deve usare per parlare con il server in esecuzione.
- **`Caps`**: capacità lette da `/props`: `reasoning`, `toggle` (ragionamento attivabile), `effort` (basso/medio/alto), `vision`, `tools` (da `chat_template_caps.supports_tools` e `supports_tool_calls` di llama.cpp; con build che non li dichiarano si cerca nel testo del template), `n_ctx`.
- **`install(variant)`**: scarica la release più recente di llama.cpp per Windows che abbia una build adatta (`cpu`, `vulkan` o `cuda`; per CUDA anche il pacchetto runtime), la estrae in `engine/bin-new` e la sostituisce a `engine/bin`. Scrive `engine/engine.json` con tag e variante.
- **`start` / `launch` / `watch`**: vedi [architettura.md](architettura.md#caricare-un-modello-engine_start). `launch` restituisce generazione, porta e chiave; `watch` è un task che segue il processo fino alla sua fine.
- **`generation`**: contatore incrementato a ogni avvio/arresto; i watcher di processi vecchi si accorgono di essere superati e smettono di toccare lo stato.
- **Log**: ultime 400 righe di stdout/stderr del motore, in memoria (`engine_logs`).
- **`Job`**: job object Windows che termina i processi figli alla chiusura dell'app.
- **Scelta della variante** (`lib.rs::variant`): impostazione `engine_variant` se è `cpu|vulkan|cuda`, altrimenti `Hardware.backend` (CUDA con una GPU NVIDIA dedicata, Vulkan con altre GPU dedicate, altrimenti CPU).

### `hf.rs`

- Le chiamate all'API di Hugging Face usano un client con compressione gzip (risposte circa un terzo). File dei modelli, motore, dettatura e pagine web usano client senza compressione, così dimensioni e riprese dei download tornano.
- L'avanzamento di una ricerca è il numero di modelli già arrivati (Hugging Face non dichiara la lunghezza della risposta) diviso quelli attesi: 1000, o meno se il conteggio dice che i risultati sono meno. Si ferma a 99 finché la pagina non è completa.
- `search(query, cursor, progress)`: pagine da 1000 risultati dall'API `huggingface.co/api/models`; il `cursor` è l'URL `next` della pagina precedente. Filtra per uso (chat/codice/embedding) e lingua.
- Ogni risultato ha `pipeline` (il compito dichiarato su Hugging Face) e `uncensored`: vero se nome o etichette contengono `uncensored`, `abliterat`, `decensored` o `heretic` (non esiste un campo ufficiale).
- `maker` è il proprietario del modello di partenza (etichetta `base_model:`), oppure l'autore del repository. `avatar(nome)` ne restituisce il logo, solo da `cdn-avatars.huggingface.co` (unico dominio esterno ammesso per le immagini nella CSP).
- `details(id)`: elenco dei file `.gguf` con dimensione reale, quantizzazione, compatibilità, file consigliato e eventuale proiettore di visione.
- Per l'elenco non scarica i dettagli: **stima** parametri (dal nome), dimensione (bit per peso della quantizzazione) e compatibilità.
- Quantizzazioni preferite per il file consigliato, dalla migliore: `Q4_K_M, Q5_K_M, Q4_K_S, Q4_0, Q6_K, Q5_K_S, Q8_0, Q3_K_M` (costante `QUANT_PREF` in `hf.rs`).

### `downloads.rs`

- Un *job* per ogni file scelto, identificato da `<repo>/<file>`, con le sue parti (file divisi, proiettore).
- File di destinazione: `models/<autore>/<repo>/<file>`; durante il download `<file>.part`. La ripresa legge la dimensione del `.part`.
- Stati: `running | paused | done | error`. Una pausa annulla il trasferimento in corso mantenendo il `.part`; la rimozione di un download attivo cancella i file parziali.
- `library()`: percorre la cartella dei modelli e produce un elemento per modello; salta i proiettori (`mmproj`) e le parti successive alla prima dei file divisi.

### `hardware.rs`

- RAM totale/libera con `GlobalMemoryStatusEx`, nome CPU dal registro, GPU con DXGI (esclusi gli adattatori software).
- GPU "dedicata" se ha almeno 1,5 GiB di VRAM dedicata; altrimenti è integrata e condivide la RAM.
- `compat(size)`: memoria necessaria ≈ `size × 1,1 + 1 GiB`. Livelli:
  - `great`: entra nel 95% della VRAM
  - `good`: entra in 90% VRAM + 60% RAM
  - `tight`: entra in 90% VRAM + 85% RAM
  - `no`: altrimenti

### `settings.rs`

- `Settings` (con `#[serde(default)]`: i campi mancanti nei file vecchi prendono il valore di default). Campi in [dati-e-configurazione.md](dati-e-configurazione.md#settingsjson).
- Scrittura atomica (`write_json`): scrive su `.tmp` e poi rinomina.
- Conversazioni: `chats/<id>.json`, uno per chat. L'ID è validato (alfanumerico, `-`, `_`, max 64).

### `voice.rs`

- Scarica da GitHub l'asset `whisper-bin-x64.zip` della release più recente di whisper.cpp e dal Hub il modello `ggml-small-q5_1.bin`. Entrambi sono verificati con SHA-256: lo zip contro il `digest` pubblicato da GitHub (senza digest non si installa), il modello contro la costante `MODEL_SHA256`; se cambi modello va aggiornata. Un file che non corrisponde viene cancellato.
- `transcribe(wav, lang)`: scrive il WAV in `voice/rec-<timestamp>.wav`, esegue `whisper-cli` (`--no-timestamps --no-prints`), cancella il file e restituisce il testo, scartando le righe come `[BLANK_AUDIO]` o `(music)`. `lang` è un codice di due lettere o `auto`.

## Comandi Tauri

Registrati in `lib.rs` (`generate_handler!`). Tutti restituiscono `Result<_, String>` quando possono fallire.

| Comando | Argomenti | Descrizione |
| --- | --- | --- |
| `get_hardware` | – | Hardware rilevato |
| `ram_free` | – | Memoria fisica libera in byte, in questo momento (l'interfaccia la legge ogni ~2,5 s) |
| `web_search` | `query` | Ricerca su DuckDuckGo (pagina HTML, senza chiave): fino a 8 risultati `{title, url, snippet}`. Usata dallo strumento `web_search` del modello |
| `web_fetch` | `url` | Scarica una pagina http(s) e restituisce il testo leggibile (max ~12 000 caratteri). Rifiuta indirizzi locali o privati (loopback, reti private, link-local, 100.64/10, IPv4 dentro IPv6) anche quando sono il risultato della risoluzione del nome: il DNS viene interrogato prima, tutti gli IP devono essere pubblici e la connessione usa proprio quegli IP (niente DNS rebinding). I reindirizzamenti sono seguiti a mano, max 5, con gli stessi controlli a ogni passo |
| `get_settings` / `save_settings` | `settings` | Legge / salva le impostazioni (scrittura su disco + stato in memoria) |
| `config_path` | – | Percorso completo di `settings.json` |
| `reveal_config` | – | Apre Esplora risorse con `settings.json` selezionato (o la cartella se il file non esiste) |
| `hf_avatar` | `name` | URL del logo di un'organizzazione o di un utente di Hugging Face, `null` se non ne ha caricato uno |
| `hf_search` | `query`, `cursor`, `request` | Pagina di risultati della ricerca |
| `hf_details` | `id` | Dettagli e file di un modello |
| `download_start` | `repo`, `name`, `parts` | Avvia (o riprende) il download di un file e delle sue parti |
| `download_pause` / `download_resume` / `download_remove` | `id` | Controllo dei download |
| `downloads_list` | – | Download in corso e completati |
| `models_dirs` | – | `[cartella in uso, cartella di default]` |
| `open_models_dir` | – | Apre la cartella dei modelli in Esplora risorse |
| `library_list` | – | Modelli presenti su disco |
| `library_delete` | `path` | Elimina il modello (tutte le parti); il proiettore di visione viene tolto quando nessun altro modello nella cartella lo usa |
| `engine_status` | – | Stato corrente del motore |
| `engine_logs` | – | Log del motore |
| `engine_install` | – | Installa/aggiorna il motore |
| `engine_start` | `path` | Carica un modello (installa il motore se manca) e memorizza `last_model` |
| `engine_stop` | – | Scarica il modello e ferma il motore |
| `chats_list` / `chat_load` / `chat_save` / `chat_rename` / `chat_delete` / `chats_clear` | vari | Gestione delle conversazioni |
| `chat_export` | `name`, `markdown`, `json` | Apre la finestra "Salva con nome" (`tauri-plugin-dialog`, filtri Markdown e JSON) e scrive il file; l'estensione scelta decide quale dei due testi salvare (senza estensione: `.md`). Restituisce `false` se l'utente annulla |
| `voice_status` | – | `true` se programma e modello vocale sono installati |
| `voice_install` | – | Scarica programma e modello vocale |
| `voice_transcribe` | WAV nel corpo, `lang` negli header | Trascrive una registrazione |

## Eventi verso l'interfaccia

| Evento | Payload | Quando |
| --- | --- | --- |
| `engine` | `Status` | A ogni cambio di stato del motore |
| `download` | `Progress` | A ogni avanzamento o cambio di stato di un download |
| `search` | `{request, percent}` | Mentre arriva la risposta di `hf_search`; `request` è il numero passato dall'interfaccia |
| `voice` | `(fatti, totali)` in byte | Durante il download dei componenti vocali |

## Dipendenze principali

`tauri` 2 con `tauri-plugin-updater` e `tauri-plugin-dialog`, `reqwest` (HTTP, streaming), `tokio`, `serde`/`serde_json`, `zip`, `futures-util`, `windows` (job object, DXGI, registro, memoria). Profilo release: `opt-level = "s"`, LTO, `panic = "abort"`, simboli rimossi.

## Convenzioni

- Gli errori verso l'interfaccia sono stringhe già leggibili (spesso in inglese): l'interfaccia le mostra in un avviso.
- Ogni percorso proveniente dall'interfaccia è validato prima dell'uso (`checked_model`, `local_path`, `chat_path`).
- Messaggi d'errore: i comandi restituiscono testi fissi in inglese; l'interfaccia li traduce con `errText()` (`src/lib/i18n.ts`, tabella `ERRORS`). Un nuovo messaggio d'errore pensato per l'utente va aggiunto lì, con la chiave nei due dizionari.
- Nuovo comando: scrivere la funzione con `#[tauri::command]`, aggiungerla a `generate_handler!`, aggiungere il caso nel mock dell'interfaccia (`src/lib/mock.ts`) e questa tabella.
