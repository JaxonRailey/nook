# Sviluppo e rilascio

## Prerequisiti

- Windows 10/11 a 64 bit.
- [Node.js](https://nodejs.org) e [pnpm](https://pnpm.io).
- Toolchain Rust (`rustup`, target `x86_64-pc-windows-msvc`) e Microsoft C++ Build Tools.
- WebView2 (già presente su Windows 11; l'installer lo scarica se manca).
- Per l'installer: NSIS viene scaricato da Tauri al primo `tauri build`.

## Comandi

| Comando | Cosa fa |
| --- | --- |
| `pnpm install` | Installa le dipendenze dell'interfaccia |
| `pnpm dev` | Avvia solo l'interfaccia su `http://localhost:1420` con dati di esempio (`mock.ts`) |
| `pnpm tauri dev` | App completa: Vite + backend Rust con ricarica a caldo dell'interfaccia |
| `pnpm check` | Controllo dei tipi Svelte/TypeScript (`svelte-check`); da eseguire prima di ogni build |
| `pnpm build` | Build dell'interfaccia in `dist/` |
| `pnpm tauri build` | Build completa e installer firmato |
| `cargo check` (in `src-tauri/`) | Controllo rapido del backend |
| `cargo test` (in `src-tauri/`) | Test del backend (es. rifiuto dei percorsi che escono dalla cartella dei modelli) |

La porta di sviluppo `1420` è fissa (`strictPort`): se è occupata, Vite non parte.

Nel browser (senza Tauri) i comandi Rust non esistono: `call()` usa i dati di `mock.ts`. Serve per lavorare sulla grafica, **non** per verificare il backend.

## Struttura del progetto

```
nook/              (la cartella di lavoro può avere un nome diverso, es. `llm-local`)
├─ README.md, LICENSE, docs/, CLAUDE.md   documentazione, licenza e regole di lavoro
├─ assets/icon.png           icona sorgente (vedi "Icona dell'app")
├─ package.json, vite.config.ts, svelte.config.js, tsconfig.json
├─ website/                  sito vetrina statico (vedi "Sito vetrina")
├─ index.html, src/          interfaccia (vedi frontend.md)
└─ src-tauri/
   ├─ Cargo.toml, build.rs
   ├─ tauri.conf.json        configurazione dell'app, finestra, CSP, bundle, updater
   ├─ capabilities/          permessi della finestra principale
   ├─ icons/
   └─ src/                   backend (vedi backend.md)
```

`.gitignore` esclude dal controllo di versione: output di build (`dist/`, `src-tauri/target/`, `src-tauri/gen/`, `node_modules/`), segreti e certificati (`*.key`, `*.pem`, `*.pfx`, `*.pass`, `.env`), file di rilascio (`release/`, `website/downloads/`, `website/latest.json`) e `.claude/`. **Prima di pubblicare** controlla con `git status` che non ci sia nient'altro di riservato.

Il progetto è sotto licenza MIT (`LICENSE`).

## Sito vetrina

`website/index.html` è una pagina statica autonoma (HTML + CSS inline, nessuna dipendenza), con `icon.png`, `favicon.ico` e `og.png`. Non fa parte della build dell'app: si pubblica su qualsiasi hosting statico; oggi è su https://nook-llm.loris-af4.workers.dev/ (si carica a mano tutta la cartella `website/`).

I tag Open Graph e Twitter in testa alla pagina decidono l'anteprima su WhatsApp e social. Usano indirizzi assoluti: se il sito cambia dominio vanno aggiornati. `og.png` è 1200×630; dopo averlo cambiato i social possono mostrare ancora per un po' quello vecchio.

Gli aggiornamenti automatici non passano più dal sito ma dalle release di GitHub (vedi sotto). `website/downloads/` e `website/latest.json` sono copie locali facoltative, ignorate da git.

La galleria in cima usa schermate reali dell'app in `website/shots/` (`chat`; `pick`, la scelta del modello da caricare, `?pick`; `search`, la scheda Cerca; `models`, i modelli scaricati; `settings`; ciascuna in versione `-dark` e `-light`, scelta in base al tema del visitatore). Sono state generate con `pnpm dev` (dati di esempio di `mock.ts`) a 1180×780 px, scala 2×: per aggiornarle dopo un cambio grafico va ripetuta la cattura con gli stessi nomi. Per `search` conviene far restituire al mock, solo durante la cattura, i soli modelli di esempio (senza le copie numerate usate per provare lo scorrimento), e anche per `pick` conviene non far restituire il logo finto, così compaiono le iniziali.

Il link di download è nei tre elementi con attributo `data-download` (menu, hero, banner finale) e punta a `downloads/Nook_0.2.0_x64-setup.exe`, cioè una copia dell'installer prodotto da `pnpm tauri build` (`src-tauri/target/release/bundle/nsis/`) messa in `website/downloads/`. Ad ogni nuova versione ricopia l'installer e aggiorna il nome del file nei tre `href`. Se preferisci ospitarlo altrove (per esempio una release su GitHub), sostituisci l'`href` con l'URL reale.

## Build di rilascio

L'app produce un installer **NSIS** (`bundle.targets: ["nsis"]`) con installazione per utente (`installMode: currentUser`, niente permessi di amministratore) e compressione LZMA.

1. `pnpm check` e, se si è toccato Rust, `cargo check` in `src-tauri/`.
2. Imposta le variabili d'ambiente di firma (vedi sotto).
3. `pnpm tauri build`.

Risultati in `src-tauri/target/release/bundle/nsis/`:

| File | Uso |
| --- | --- |
| `Nook_<versione>_x64-setup.exe` | Installer da distribuire |
| `Nook_<versione>_x64-setup.exe.sig` | Firma per gli aggiornamenti automatici |

L'eseguibile "nudo" è in `src-tauri/target/release/` (il nome dipende dal pacchetto Rust).

### Firma degli aggiornamenti

Gli aggiornamenti automatici richiedono che l'installer sia firmato con la chiave privata corrispondente alla chiave pubblica incorporata in `tauri.conf.json` (`plugins.updater.pubkey`). Senza la chiave la build **fallisce** al passo di firma.

- Chiave privata (senza password): `%USERPROFILE%\.tauri\nook.key`. **Non va mai committata né condivisa** (`*.key` è in `.gitignore`). Se viene persa non si potranno più firmare aggiornamenti accettati dalle installazioni esistenti.
- Variabili da impostare prima di `pnpm tauri build` (PowerShell):

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\nook.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
pnpm tauri build
```

Una nuova chiave si genera con `pnpm tauri signer generate -w <percorso>`; poi bisogna aggiornare `pubkey` in `tauri.conf.json` (le installazioni già distribuite non accetteranno più gli aggiornamenti firmati con la chiave nuova).

### Firma Authenticode dell'installer

La firma degli aggiornamenti qui sopra è un'altra cosa: serve all'updater di Tauri. La firma **Authenticode** è quella che Windows (SmartScreen) controlla quando l'utente esegue l'installer, e richiede un certificato di firma del codice rilasciato da un'autorità (OV o EV), che il progetto non include.

`tauri.conf.json` ha `bundle.windows.signCommand` che chiama `src-tauri/sign.ps1` per ogni file da firmare (eseguibile e installer). Lo script usa `signtool.exe` (Windows SDK) e legge il certificato da variabili d'ambiente; **se non ne trova, non firma e la build prosegue** (stampa un avviso):

```powershell
# certificato nell'archivio di Windows
$env:NOOK_SIGN_THUMBPRINT = "<impronta SHA1>"
# oppure un file .pfx
$env:NOOK_SIGN_PFX = "C:\percorso\nook.pfx"; $env:NOOK_SIGN_PFX_PASSWORD = "<password>"
# facoltativo: server dei marcatori temporali (default http://timestamp.digicert.com)
$env:NOOK_SIGN_TIMESTAMP = "<url>"
pnpm tauri build
```

Senza il Windows SDK x64, `sign.ps1` ripiega su `Set-AuthenticodeSignature` di PowerShell.

**Certificato autofirmato di prova.** In `%USERPROFILE%\.tauri\` ci sono `nook-codesign.pem` (certificato pubblico, `CN=Nook`, uso "firma del codice", RSA 3072, valido 3 anni dal 11/12/2026), `nook-codesign.key.pem` (chiave privata), `nook-codesign.pfx` (i due insieme, nel formato che `signtool` richiede) e `nook-codesign.pfx.pass` (la password del `.pfx`). Per usarlo:

```powershell
$env:NOOK_SIGN_PFX = "$env:USERPROFILE\.tauri\nook-codesign.pfx"
$env:NOOK_SIGN_PFX_PASSWORD = (Get-Content "$env:USERPROFILE\.tauri\nook-codesign.pfx.pass" -Raw)
pnpm tauri build
```

Un certificato autofirmato **non è considerato attendibile** da Windows: `Get-AuthenticodeSignature` mostra `UnknownError` ("catena che termina in un'autorità non presente nell'elenco locale") e SmartScreen avvisa comunque. Serve a cambiare l'editore da "sconosciuto" a "Nook" e a provare la procedura. Sul tuo PC (e su quelli dove lo installi a mano) lo rendi attendibile con `Import-Certificate -FilePath nook-codesign.pem -CertStoreLocation Cert:\CurrentUser\Root`; per la distribuzione al pubblico serve un certificato di un'autorità riconosciuta.

Il certificato e la sua password non vanno mai committati. Per verificare: tasto destro sull'installer → Proprietà → Firme digitali, oppure `Get-AuthenticodeSignature <file>`.

### Aggiornamenti automatici

All'avvio l'app controlla l'endpoint `plugins.updater.endpoints` e, a richiesta, da **Impostazioni → Aggiornamenti**. L'endpoint deve restituire un JSON nel formato del plugin updater di Tauri 2:

```json
{
  "version": "0.2.0",
  "notes": "Cosa cambia",
  "pub_date": "2026-11-20T10:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<contenuto del file .sig>",
      "url": "https://…/Nook_0.2.0_x64-setup.exe"
    }
  }
}
```

Per pubblicare una versione: aumentare `version` in `tauri.conf.json`, `src-tauri/Cargo.toml` e `package.json`, fare la build, caricare l'installer, aggiornare il JSON con la firma del nuovo `.sig`.

I file da caricare di ogni versione si raccolgono in `release/<versione>/`: installer, `.sig`, `latest.json` e `note.md` con le novità. Per pubblicare si crea una release su GitHub (tag `v<versione>`) allegando installer, `.sig` e `latest.json`: l'app legge `latest.json` da `https://github.com/JaxonRailey/nook/releases/latest/download/latest.json`, e l'URL dell'installer dentro `latest.json` punta all'asset della stessa release. `release/` è ignorata da git: gli installer non vanno nel repository.

## Icona dell'app

L'icona in uso è la stella su sfondo viola. I file usati da Tauri sono in `src-tauri/icons/` (elencati in `bundle.icon` di `tauri.conf.json`); `assets/icon.png` ne è la sorgente. Per cambiarla: sostituire `assets/icon.png` con un PNG quadrato (consigliato 1024×1024, sfondo trasparente) e rigenerare tutte le dimensioni con:

```bash
pnpm tauri icon assets/icon.png
```

Il logo mostrato nella barra laterale dell'app è disegnato nell'interfaccia (`App.svelte`), non letto da questi file: va aggiornato a mano se cambia l'icona.

## Segnaposto da sostituire

| Segnaposto | Dove | Stato |
| --- | --- | --- |
| Endpoint degli aggiornamenti `https://github.com/JaxonRailey/nook/releases/latest/download/latest.json` | `src-tauri/tauri.conf.json` → `plugins.updater.endpoints` | Definito. È scritto dentro il programma: cambiarlo richiede una nuova build, e le installazioni già fatte continuano a usare il vecchio (le build precedenti a 0.2.0 su GitHub cercavano il sito workers.dev) |
| Nome del progetto **Nook** | vedi sotto | Definito |

### Nome del progetto

Il prodotto si scrive **Nook** nell'interfaccia, nell'installer e nei documenti. Nei nomi tecnici resta minuscolo: pacchetto Rust (`src-tauri/Cargo.toml`, libreria `nook_lib`), pacchetto npm (`package.json`), percorso della chiave di firma (`%USERPROFILE%\.tauri\nook.key`). La cartella di lavoro del progetto può mantenere il vecchio nome `llm-local`.

Dove compare il nome visibile:

- `src-tauri/tauri.conf.json`: `productName` (nome di installer e collegamenti) e titolo della finestra.
- `src/lib/api.ts`: costante `APP_NAME` (barra laterale).
- `index.html`: titolo del documento.
- User agent delle richieste di rete: `nook/<versione>` in `src-tauri/src/lib.rs`, header `User-Agent: nook` verso GitHub in `engine.rs` e `voice.rs`.
- `README.md` e questi documenti.

L'`identifier` **resta `app.llmlocal.desktop`** di proposito: determina la cartella dati (`%LOCALAPPDATA%\<identifier>`), quindi cambiarlo fa "perdere" a chi ha già l'app impostazioni, chat e modelli scaricati. Se si vuole un identificatore coerente con il nome (per esempio `app.nook.desktop`) conviene farlo **prima della prima distribuzione**, insieme a una migrazione della cartella dati.

## Aggiornare llama.cpp e whisper.cpp

Non sono incorporati nell'app: si scaricano dalle release GitHub più recenti (`ggml-org/llama.cpp`, `ggml-org/whisper.cpp`).

- **Utente**: Impostazioni → Motore → "Aggiorna motore".
- **Sviluppatore**: la scelta degli asset dipende dai nomi dei file delle release (`llama-<tag>-bin-win-<variante>-x64.zip`, `whisper-bin-x64.zip`). Se il progetto upstream cambia schema di denominazione, aggiornare `pick_assets` in `engine.rs` (o `ASSET` in `voice.rs`).
- Una nuova versione di llama.cpp può cambiare il supporto a certi modelli o proiettori di visione: vedi [risoluzione-problemi.md](risoluzione-problemi.md#il-modello-con-immagini-non-si-carica).

## Checklist prima di rilasciare

- [ ] `pnpm check` e `cargo check` senza errori
- [ ] Installer firmato con Authenticode (`Get-AuthenticodeSignature` restituisce `Valid`)
- [ ] Versione aumentata in `tauri.conf.json`, `Cargo.toml`, `package.json`
- [ ] Release GitHub creata con installer, `.sig` e `latest.json` della nuova versione
- [ ] Provato con un modello reale: caricamento, chat, immagini se supportate, server API, spegnimento
- [ ] Installer provato su un profilo pulito (senza cartella dati)
- [ ] Documentazione aggiornata (vedi [README della documentazione](README.md#mantenere-la-documentazione-aggiornata))
