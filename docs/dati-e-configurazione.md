# Dati e configurazione

## Dove vengono salvati i dati

Cartella dati dell'app: `%LOCALAPPDATA%\app.llmlocal.desktop\` (derivata dall'`identifier` in `tauri.conf.json`; cambiarlo sposta la cartella e fa "perdere" i dati esistenti).

```
app.llmlocal.desktop\
├─ settings.json            impostazioni (vedi sotto)
├─ chats\
│  └─ <id>.json             una conversazione per file
├─ models\                  cartella dei modelli (modificabile dalle impostazioni)
│  └─ <autore>\<repo>\…\*.gguf
├─ engine\
│  ├─ bin\                  llama.cpp (llama-server.exe e librerie)
│  ├─ bin-new\              area temporanea durante un aggiornamento del motore
│  └─ engine.json           tag e variante installati
└─ voice\
   ├─ bin\                  whisper.cpp (whisper-cli.exe)
   └─ ggml-small-q5_1.bin   modello vocale
```

Il percorso completo di `settings.json` è mostrato in **Impostazioni → Archiviazione → File di configurazione**, con i pulsanti per copiarlo e mostrarlo in Esplora risorse.

Non c'è un database né dati nel registro di sistema.

## `settings.json`

Scritto dal backend a ogni salvataggio (scrittura atomica: file `.tmp` poi rinomina). Se un campo manca o il file è assente/danneggiato, si usano i valori di default. Si può modificare a mano **con l'app chiusa**.

| Campo | Tipo | Default | Significato |
| --- | --- | --- | --- |
| `system_prompt` | testo | vuoto | Istruzioni inviate al modello all'inizio di ogni conversazione |
| `api_enabled` | booleano | `true` | Server API attivo: altri programmi possono usare il modello. Vedi [server-api.md](server-api.md) |
| `port` | numero | `8080` | Porta del server API (1024–65535) |
| `lan` | booleano | `false` | Ascolta su `0.0.0.0` (rete locale) invece che su `127.0.0.1`. Ha effetto solo con `api_enabled` |
| `api_key` | testo | vuoto | Chiave API richiesta dal server. Non resta mai vuota: al primo avvio, con file di versioni precedenti o se la svuoti, Nook ne genera una casuale (24 byte in esadecimale) e la salva. Ha effetto solo con `api_enabled` |
| `ctx_auto` | booleano | `true` | Contesto automatico: massimo del modello (dall'intestazione GGUF), ridotto in base alla RAM libera al caricamento. Se manca nel file vale `true` |
| `ctx_size` | numero | `8192` | Dimensione del contesto in token (minimo 512), usata solo con `ctx_auto` disattivato |
| `gpu_layers` | numero | `-1` | Livelli del modello sulla GPU; `-1` = decide il motore |
| `models_dir` | testo | vuoto | Cartella dei modelli; vuoto = `models\` nella cartella dati |
| `engine_variant` | testo | `auto` | `auto`, `cpu`, `vulkan` o `cuda` |
| `last_model` | testo | vuoto | Ultimo modello caricato (percorso del file) |
| `accent` | testo | `violet` | Colore d'accento dell'interfaccia: `violet`, `blue`, `teal`, `green`, `amber`, `orange`, `pink` o `graphite` |
| `language` | testo | `auto` | Lingua dell'interfaccia: `auto` (segue il sistema operativo), `it` o `en`. Se manca nel file vale `auto` |
| `logos` | booleano | `true` | Mostra i loghi di chi ha creato i modelli (richiesti a Hugging Face). Se manca nel file vale `true` |
| `params` | oggetto | — | Parametri di campionamento (gestiti dall'interfaccia) |
| `filters` | oggetto | — | Filtri della ricerca (gestiti dall'interfaccia) |

`params`: `temperature` (0,7), `top_p` (0,95), `top_k` (40), `min_p` (0,05), `repeat_penalty` (1), `max_tokens` (0 = illimitato), `seed` (−1 = casuale), `reasoning` (true), `effort` (`low|medium|high`, default `medium`), `tools` (false: strumenti locali offerti al modello), `web` (false: ricerca web offerta al modello).

`filters`: `compat`, `maxParams`, `maxGb`, `reasoning`, `vision`, `tools`, `trusted`, `uncensored`, `types` (elenco tra `text`, `image`, `audio`, `video`), `kind`, `language`, `ctx`, `quant` (elenco di famiglie, es. `["Q4", "IQ3"]`; il vecchio valore singolo viene convertito all'avvio), `updated` (valore 0, stringa vuota o elenco vuoto = nessun filtro). I valori di default sono in `DEFAULT_FILTERS` (`src/lib/state.svelte.ts`).

Aggiungere un campo: struct e `Default` in `src-tauri/src/settings.rs`, tipo in `src/lib/types.ts`, valore nel mock (`mock.ts`) e questa tabella.

## Conversazioni (`chats\<id>.json`)

```json
{
  "id": "uuid",
  "title": "Primi 60 caratteri del primo messaggio",
  "created": 1763200000000,
  "updated": 1763200123456,
  "messages": [
    { "role": "user", "content": "…", "images": ["data:image/png;base64,…"], "files": [{ "name": "a.txt", "text": "…" }] },
    { "role": "assistant", "content": "…", "reasoning": "…", "stats": { "prompt": 12, "completion": 80, "ms": 4200, "tps": 19.1 }, "error": "…" }
  ]
}
```

- `created` e `updated` sono millisecondi Unix. `images`, `files`, `reasoning`, `tools` (elenco `{id, name, args, result}` degli strumenti chiamati dal modello), `stats`, `error` sono facoltativi.
- Le immagini sono incorporate nel file come data URL: le chat con molte immagini possono diventare pesanti.
- Il nome del file è l'`id` (solo lettere, cifre, `-`, `_`, massimo 64 caratteri).
- L'elenco delle chat legge tutti i file della cartella; un file non valido viene ignorato.

## Modelli su disco

- Percorso: `<cartella modelli>\<autore>\<repo>\<file>.gguf`, come sul Hub (le sottocartelle del repo sono mantenute).
- Download in corso: `<file>.gguf.part`.
- Un proiettore di visione è un file con `mmproj` nel nome, nella stessa cartella del modello: viene passato automaticamente al motore e non compare come modello a sé.
- Modelli divisi in parti (`…-00001-of-00003.gguf`): in libreria compare una sola voce, con la dimensione totale.
- Si possono copiare a mano file `.gguf` dentro la cartella dei modelli: appaiono nella libreria: l'elenco si aggiorna all'apertura della vista e quando la finestra torna in primo piano.

## Cosa NON viene salvato

Chiavi o credenziali di servizi esterni (non ce ne sono), telemetria, statistiche d'uso. L'unico segreto è la chiave API del server, in chiaro in `settings.json`: proteggila come ogni file nel tuo profilo utente.
