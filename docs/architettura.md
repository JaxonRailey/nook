# Architettura

## Panoramica

Nook è un'app [Tauri 2](https://tauri.app) per Windows. Tre livelli:

| Livello | Tecnologia | Responsabilità |
| --- | --- | --- |
| Interfaccia | Svelte 5, TypeScript, Vite | Viste (chat, modelli, impostazioni), stato, rendering del markdown, chiamate all'API del modello |
| Backend | Rust (Tauri) | Hardware, impostazioni, ricerca e download dei modelli, gestione del motore, dettatura, file locali |
| Motore | `llama-server` (llama.cpp) | Esegue il modello ed espone l'API HTTP compatibile con OpenAI |

```
┌───────────────────────── finestra Tauri (WebView2) ─────────────────────────┐
│  Svelte: viste, stato ($state), markdown, highlight                         │
└───────┬───────────────────────────────┬─────────────────────────────────────┘
        │ invoke / eventi (IPC)         │ fetch http://127.0.0.1:<porta>/v1/…
┌───────▼──────────────┐        ┌───────▼───────────────┐
│  Backend Rust        │ spawn  │  llama-server.exe     │◄── altri programmi
│  lib.rs + moduli     ├───────►│  (processo figlio)    │    (se API attiva)
└──┬────────┬──────────┘        └───────────────────────┘
   │        │
   │        └─► Hugging Face (ricerca, download .gguf)   GitHub (release llama.cpp / whisper.cpp)
   └─► %LOCALAPPDATA%\app.llmlocal.desktop\  (impostazioni, chat, modelli, motore)
```

## Scelte di progetto

- **Il motore è un processo separato, non una libreria.** `llama-server` viene scaricato dalle release ufficiali di llama.cpp e avviato come figlio. Così l'app non deve compilare né linkare llama.cpp, e il motore si aggiorna senza rilasciare una nuova versione dell'app.
- **La chat usa la stessa API degli altri programmi.** L'interfaccia chiama direttamente `http://127.0.0.1:<porta>/v1/chat/completions` in streaming. Un solo percorso da mantenere e testare.
- **Il backend non fa da proxy.** Non intercetta il traffico del modello: lo avvia, ne osserva lo stato e legge le sue capacità (`/props`).
- **Compatibilità stimata, non misurata.** Dato il peso di un file GGUF, `Hardware::compat` lo confronta con RAM e VRAM rilevate (con un margine) e restituisce un livello. È una stima pensata per orientare la scelta.
- **Tutto sul disco, in file semplici.** Impostazioni in un JSON, una conversazione = un file JSON, modelli nella struttura delle repo di Hugging Face. Niente database.
- **Il processo figlio non sopravvive all'app.** I processi avviati sono assegnati a un *job object* di Windows con `KILL_ON_JOB_CLOSE`: se l'app si chiude o si blocca, il sistema termina anche il motore.

## Flussi principali

### Avvio dell'app

1. `lib.rs::run` registra il plugin updater, calcola la cartella dati (`app_local_data_dir`), crea `Engine`, rileva l'hardware (`Hardware::detect`) e carica `settings.json`.
2. L'interfaccia (`state.svelte.ts::init`) legge impostazioni, hardware, stato del motore, libreria, download e chat; si iscrive agli eventi `engine`, `download` e `voice`.
3. Controllo aggiornamenti silenzioso (`checkUpdate(false)`): se fallisce non mostra nulla.

### Caricare un modello (`engine_start`)

1. Il percorso viene validato (`checked_model`: deve essere un `.gguf` dentro la cartella dei modelli).
2. Se il motore non è installato lo si scarica (`Engine::install`).
3. Si cerca un file `*mmproj*` nella stessa cartella del modello (`mmproj_for`): se c'è, il modello avrà visione.
4. `Engine::start` ferma l'eventuale istanza precedente e chiama `launch`, che costruisce la riga di comando (vedi sotto) e avvia il processo.
5. Un *watcher* controlla ogni 350 ms il processo e `/health`. Quando risponde, legge `/props` (template, visione, contesto) e porta lo stato a `ready`. Se il processo termina, lo stato diventa `error` con le ultime righe di log.
6. Ogni cambio di stato è emesso come evento `engine`.

**Riga di comando del motore** (`Engine::launch`):

| Parametro | Valore |
| --- | --- |
| `--model` | file GGUF scelto |
| `--host` | `0.0.0.0` se "rete locale" è attivo, altrimenti `127.0.0.1` (sempre `127.0.0.1` con API disattivata) |
| `--port` | porta scelta nelle impostazioni (porta libera casuale con API disattivata) |
| `--ctx-size` | con `ctx_auto` il valore calcolato da `gguf::auto_ctx`, altrimenti `ctx_size` |
| `--jinja --no-webui` | template Jinja del modello, interfaccia web integrata spenta |
| `--n-gpu-layers` | solo se l'impostazione non è `-1` (automatico) |
| `--mmproj` | se esiste un proiettore di visione |
| `--api-key` | chiave dell'utente (mai vuota: se manca se ne genera una casuale), oppure una chiave casuale con API disattivata |

**Ripiego senza visione.** Se il motore termina durante l'avvio con un errore del proiettore multimodale (`mtmd_init…` / "multimodal model"), il watcher rilancia lo stesso modello **senza** `--mmproj` e scrive una riga di log. Il modello funziona solo testo invece di fallire.

### Server API acceso o spento

L'impostazione `api_enabled` non spegne il motore (serve alla chat): ne cambia l'esposizione. Dettagli in [server-api.md](server-api.md#attivo-e-disattivato). Il backend comunica all'interfaccia la porta e la chiave effettivamente in uso (`Status.port`, `Status.key`), e la chat usa quelle.

### Chat

1. `chat.svelte.ts::generate` compone i messaggi (prompt di sistema, cronologia, file allegati come testo, immagini come `image_url`).
2. Chiama `/v1/chat/completions` con `stream: true` e i parametri di campionamento; per i modelli con ragionamento passa `enable_thinking` e/o `reasoning_effort` in base alle capacità lette da `/props`.
3. Legge lo stream SSE: accumula `content` e `reasoning_content`, calcola durata, token al secondo e utilizzo dei token.
4. A risposta conclusa salva la conversazione (`chat_save`) e aggiorna l'elenco.

### Ricerca e download dei modelli

- **Ricerca** (`hf_search`): interroga l'API di Hugging Face filtrando i modelli GGUF; l'ordine "più scaricati" o "più recenti" è del server, gli altri (dimensione, parametri) sono applicati lato interfaccia sui risultati già caricati, così come i filtri (compresi tipo, quantizzazioni e modelli sbloccati). Il numero totale dei risultati è letto, quando possibile, dall'endpoint della pagina dei modelli (best effort).
- **Dettagli** (`hf_details`): chiamati solo all'apertura di un modello; restituiscono l'elenco reale dei file con dimensioni, compatibilità e file consigliato.
- **Download** (`download_start`…): ogni file va in `models/<autore>/<repo>/…` con estensione `.part` durante lo scaricamento e riprende da dove si era fermato. L'avanzamento è emesso con l'evento `download`. I modelli divisi in più parti e i proiettori di visione sono scaricati insieme.

### Dettatura

L'interfaccia registra il microfono, converte in WAV a 16 kHz mono e invia i byte a `voice_transcribe`, che li passa a `whisper-cli` (whisper.cpp). Programma (~9 MB) e modello (~190 MB, `ggml-small-q5_1`) si scaricano al primo uso (`voice_install`).

### Aggiornamenti dell'app

Il plugin `tauri-plugin-updater` legge un file JSON dall'endpoint configurato in `tauri.conf.json`, verifica la firma con la chiave pubblica incorporata e scarica l'installer. Vedi [sviluppo-e-rilascio.md](sviluppo-e-rilascio.md#aggiornamenti-automatici).

## Sicurezza

- **CSP** (`tauri.conf.json`): `default-src 'self'`; connessioni consentite solo a `self`, all'IPC e a `http://127.0.0.1:*` (il motore locale).
- **Percorsi**: `downloads::local_path` rifiuta nomi vuoti, `.`/`..`, e caratteri `\`, `:`, NUL, così nessun file può uscire dalla cartella dei modelli; `chat_path` fa lo stesso per le chat.
- **Origini dei download**: il motore è scaricato solo da URL `https://github.com/`; gli ID dei modelli sono validati (`hf::valid_repo`).
- **Markdown delle risposte**: l'output del modello non è fidato; il rendering passa da DOMPurify. L'evidenziazione del codice produce HTML dal testo già scappato.
- **Rete locale**: l'API è raggiungibile da altri dispositivi solo se l'utente attiva "Consenti l'accesso dalla rete locale"; la chiave API c'è sempre (vedi [server-api.md](server-api.md#sicurezza)).
