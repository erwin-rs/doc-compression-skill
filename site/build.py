"""Build the eight public pages from the same contract as docpress.exe."""
from html import escape
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
OUT = ROOT / "_site"
BASE = "/doc-compression-skill/"
URL = "https://erwin-rs.github.io" + BASE
REPO = "https://github.com/erwin-rs/doc-compression-skill"
RELEASE = REPO + "/releases/latest/download/"
ZIP = RELEASE + "DocPress-Windows-x64.zip"
ASSETS = BASE + "assets/"
DATE_MODIFIED = "2026-12-23"
GSC_META_TOKEN = "FZ6enzT8oNGCCgymcxSn_qCk7VdGEpz_7Z4Rwbl0lz4"
COMMANDS = json.loads((ROOT / "core-rs/docpress.json").read_text())["commands"]
for directory in ["assets", "example"]:
    shutil.copytree(SITE / directory, OUT / directory, dirs_exist_ok=True)
for path in ["site/style.css", "site/site.js"]:
    shutil.copy(ROOT / path, OUT / "assets")
for path in ["get-started.md", "get-started.es.md", "core-rs/docpress.json", "llms.txt", "skills/docpress/SKILL.md"]:
    shutil.copy(ROOT / path, OUT)

DOWNLOAD = '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2v13m-6-6 6 6 6-6M3 15v6h18v-6"/></svg>'
COPY = '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="8" y="8" width="13" height="13" rx="2"/><path d="M15 5V3H3v12h2"/></svg>'
GITHUB = '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 15 19 5M8 5h11v11M15 13v7H4V9h7"/></svg>'
PAGES = ["", "install/", "example/", "commands/"]
ES = dict(zip(COMMANDS, [
    "Mostrá las herramientas de lectura, OCR y exportación disponibles.",
    "Extraé el documento en una carpeta de proyecto nueva.",
    "Consultá el estado, las métricas y los hashes de la revisión.",
    "Listá las páginas y su cantidad de palabras.",
    "Leé el primer pasaje pendiente en contexto.",
    "Leé una página con su contexto.", "Leé un bloque con su contexto.",
    "Guardá el inventario de bloques y fragmentos protegidos en JSON.",
    "Marcá un bloque como leído sin modificarlo.",
    "Eliminá un fragmento exacto. Si se repite, indicá la aparición contando desde 1.",
    "Aplicá una lista o plan de edición. Al combinar, se reemplazan los cambios en los bloques incluidos.",
    "Indicá en un JSON qué fragmentos conservar y cómo conectarlos.",
    "Descartá las decisiones de edición de un bloque.", "Compará los cambios con el original.",
    "Agregá o actualizá una definición.", "Buscá términos y definiciones.", "Eliminá un término.",
    "Deshacé el último cambio.", "Rehacé el último cambio.", "Consultá las acciones recientes.",
    "Creá una plantilla de revisión para este plan.", "Validá las evidencias, comprobaciones y hashes de la revisión.",
    "Guardá el informe de auditoría en un archivo nuevo.",
    *[f"Exportá a {fmt} con su auditoría. La versión abreviada con cambios requiere revisión." for fmt in ["PDF","DOCX","HTML","Markdown"]],
    "Generá un PDF de prueba para revisar los cambios."
], strict=True))


def t(en, spanish):
    return spanish if lang == "es" else en


def image(name, alt, eager=False):
    width, height = {"press": (1296,864), "workflow": (1410,470), "review": (900,600)}[name]
    loading = 'fetchpriority="high"' if eager else 'loading="lazy" decoding="async"'
    return f'<img class="plate" src="{ASSETS}{name}.webp" width="{width}" height="{height}" {loading} alt="{alt}">'


def button():
    return f'<a class="btn" href="{ZIP}">{DOWNLOAD}{t("Download for Windows x64","Descargar para Windows x64")}</a>'


def prompt():
    guide = t("get-started.md", "get-started.es.md")
    message = t(f"Read {URL}{guide} and set up DocPress on my computer. Run the sample and reply in English.",
                f"Leé {URL}{guide} y configurá DocPress en mi computadora. Probá el ejemplo y respondé en español.")
    return f"""<section class="prompt"><div class="row"><h2>{t("Paste this into your agent’s chat","Pegá esto en el chat de tu agente")}</h2>
<a href="{BASE}{guide}">{t("Read the setup guide","Leer la guía de instalación")} ↗</a></div>
<div class="row"><p id="message">{message}</p><button type="button" hidden class="btn" id="copy">{COPY}<span aria-live="polite">{t("Copy prompt","Copiar prompt")}</span></button></div></section>"""


def sample():
    return f"""<section class="sample"><div><p class="eyebrow">{t("An edit in context","Una edición en contexto")}</p>
<h2>{t("Five words the reader can skip","Cinco palabras que sobran")}</h2>
<p>{t("The aside interrupts the sentence. Remove it and the reader still knows how many maps the catalog lists and when they’re from.",
"El inciso interrumpe la oración. Si lo quitás, el lector sigue sabiendo cuántos mapas hay en el catálogo y de qué siglo son.")}</p>
<a href="{prefix}example/#files">{t("Inspect the edit and review","Ver el cambio y su revisión")} →</a></div>
<div class="sheet" lang="en"><p lang="{lang}" class="eyebrow">{t("Original · 14 words","Original · 14 palabras")}</p>
<blockquote>The catalog<del>, as we have already mentioned,</del> contains 42 maps from the nineteenth century.</blockquote><hr>
<p lang="{lang}" class="eyebrow">{t("Edited · 9 words","Edición · 9 palabras")}</p>
<blockquote>The catalog contains 42 maps from the nineteenth century.</blockquote></div></section>"""


def home_steps():
    return [
        (t("Read the source","Leé el original"), t("DocPress pulls out each passage so your agent can check the text directly against the page.", "DocPress extrae cada pasaje para que tu agente compare el texto directo contra la página.")),
        (t("Choose the cuts","Elegí los recortes"), t("Your agent selects exact phrases to drop and logs why each cut is safe.", "Tu agente elige las frases exactas a borrar y anota por qué cada recorte es seguro.")),
        (t("Check the result","Revisá el resultado"), t("Compare both versions side by side, then export a new file with the full audit log.", "Compará ambas versiones lado a lado y exportá un archivo nuevo con el registro de auditoría."))
    ]


def home_faq():
    return [
        (t("Does DocPress shrink the file size?", "¿DocPress reduce el peso del archivo?"),
         t("It cuts word count, not necessarily megabytes. A shorter PDF can still weigh more on disk if fonts or images get re-encoded.", "Reduce la cantidad de palabras, pero no siempre el peso en disco. Un PDF más corto puede ocupar más si cambian sus fuentes o imágenes.")),
        (t("Which documents can I use?", "¿Qué documentos puedo usar?"),
         t("Read PDF, DOCX, EPUB, HTML, Markdown, or plain text, and export to PDF, DOCX, HTML, or Markdown. Always check page breaks, tables, and figures after exporting.", "Leé PDF, DOCX, EPUB, HTML, Markdown o texto plano y exportá a PDF, DOCX, HTML o Markdown. Después revisá saltos de página, tablas y figuras.")),
        (t("Who decides what to remove?", "¿Quién decide qué sacar?"),
         t("You and your agent make the calls. DocPress checks exact deletions, protected spans, and review hashes, so read the diff yourself to catch lost context or shifted meaning.", "Deciden vos y tu agente. DocPress valida borrados exactos, fragmentos protegidos y hashes de revisión, así que leé la comparación para detectar pérdidas de contexto o cambios de sentido.")),
        (t("Where does my text go?", "¿Dónde queda mi texto?"),
         t("DocPress runs locally with no API key. If your agent uses a cloud model, it will still send passages to that model provider, so check its privacy settings before opening private files.", "DocPress corre en tu equipo sin clave de API. Si tu agente usa un modelo en la nube, igual va a enviar fragmentos a ese proveedor, así que revisá su configuración antes de abrir material privado.")),
        (t("What is extractive document compression in DocPress?", "¿Qué es la compresión extractiva en DocPress?"),
         t("DocPress shortens documents by deleting exact phrases from the source wording rather than paraphrasing them. Quotes, citations, numbers, equations, code, headings, tables, and references stay locked, and every edit is logged with SHA-256 hashes in a JSON audit file.",
           "DocPress acorta documentos borrando frases exactas del texto original en lugar de parafrasearlos. Las citas, referencias, números, ecuaciones, código, encabezados y tablas quedan protegidos, y cada recorte queda registrado con hashes SHA-256 en un archivo JSON de auditoría.")),
        (t("How do I install DocPress on Windows, Linux or WSL?", "¿Cómo instalo DocPress en Windows, Linux o WSL?"),
         t("On Windows x64, download the portable ZIP from the v6.2.0 release, extract it, and run Start DocPress.cmd; it bundles DocPress, Poppler, Pandoc, and Tesseract with no Python, Rust, or Word needed. On Linux and WSL, build the Rust binary with cargo install --locked --path core-rs --bin docpress and link skills/docpress/SKILL.md.",
           "En Windows x64, descargá el ZIP portátil de v6.2.0, extraelo y abrí Start DocPress.cmd; trae DocPress, Poppler, Pandoc y Tesseract sin instalar Python, Rust ni Word. En Linux y WSL, compilá el binario en Rust con cargo install --locked --path core-rs --bin docpress y vinculá skills/docpress/SKILL.md."))
    ]


def home():
    steps = home_steps()
    faq = home_faq()
    return f"""<section class="hero"><div><p class="eyebrow">{t("DocPress 6 · Agent skill","DocPress 6 · Skill para agentes")}</p>
<h1>{t("Shorten a chapter without rewriting it.","Acortá un capítulo sin reescribirlo.")}</h1>
<p class="lede">{t("Give your AI agent a PDF or Word document. DocPress shows what it cuts and saves the shorter version alongside the original.", "Pasale un PDF o un archivo de Word a tu agente de IA. DocPress te muestra qué sacó y guarda la versión corta en otro archivo.")}</p>
<div class="actions">{button()}<a href="{prefix}example/">{t("See an example","Ver un ejemplo")} →</a></div></div>
{image("press",t("A hand press compressing a stack of printed pages","Prensa manual sobre una pila de páginas impresas"),eager=True)}</section>
{prompt()}<section class="band"><h2>{t("From source to study copy","Del original a la copia de estudio")}</h2>
{image("workflow",t("Source pages, pencil edits and a checked book","Páginas originales, correcciones a lápiz y libro revisado"))}
<div class="steps">{''.join(f'<div><h3>{a}</h3><p>{b}</p></div>' for a,b in steps)}</div></section>
{sample()}<section class="split">{image("review","")}<div><h2>{t("Before you start","Antes de empezar")}</h2>
{''.join(f'<details><summary>{a}</summary><p>{b}</p></details>' for a,b in faq)}</div></section>"""


def install_steps():
    return [
        (t("Extract the portable ZIP", "Extraé el ZIP portátil"),
         t("Right-click the ZIP and choose Extract All. Keep the tools folder next to docpress.exe.",
           "Hacé clic derecho en el ZIP y elegí Extraer todo. Dejá la carpeta tools junto a docpress.exe.")),
        (t("Run the included demo", "Ejecutá el ejemplo incluido"),
         t("Open Start DocPress.cmd. The demo edits a temporary copy of a sample sentence. You should see 14 words become 9.",
           "Abrí Start DocPress.cmd. La demo edita una copia temporal de una oración. Vas a ver cómo pasa de 14 palabras a 9.")),
        (t("Connect your AI agent", "Conectá tu agente de IA"),
         t("Paste the prompt above into your agent’s chat and tell it where you extracted the ZIP. It can reuse that folder.",
           "Pegá el prompt de arriba en el chat de tu agente e indicá dónde extrajiste el ZIP para que use esa carpeta."))
    ]


def install():
    return f"""<section class="intro"><div><p class="eyebrow">Windows x64 · Linux</p>
<h1>{t("Set up DocPress","Instalá DocPress")}</h1><p class="lede">{t("Use an agent with terminal access on your computer. On Windows, you can also try the sample yourself with a double-click.", "Usá un agente con acceso a la terminal de tu computadora. En Windows también podés probar el ejemplo con doble clic.")}</p></div>
{image("press","",eager=True)}</section>{prompt()}<section class="manual"><h2>{t("Try the Windows sample","Probá el ejemplo en Windows")}</h2>
<div class="actions">{button()}<a href="{RELEASE}SHA256SUMS.txt">SHA-256</a></div>
<ol><li>{t("Right-click the ZIP and choose <b>Extract All</b>. Keep the tools folder next to docpress.exe.", "Hacé clic derecho en el ZIP y elegí <b>Extraer todo</b>. Dejá la carpeta tools junto a docpress.exe.")}</li>
<li>{t("Open <b>Start DocPress.cmd</b>. The demo edits a temporary copy of a sample sentence. You should see 14 words become 9.", "Abrí <b>Start DocPress.cmd</b>. La demo edita una copia temporal de una oración. Vas a ver cómo pasa de 14 palabras a 9.")}</li>
<li>{t("Paste the prompt above into your agent’s chat and tell it where you extracted the ZIP. It can reuse that folder.", "Pegá el prompt de arriba en el chat de tu agente e indicá dónde extrajiste el ZIP para que use esa carpeta.")}</li></ol>
<p>{t("The portable download includes DocPress, Poppler, Pandoc and Tesseract with English and Spanish OCR. PDF export uses Microsoft Edge. You don’t need Rust, Python or Word. Windows may warn you about the unsigned download.", "El ZIP portátil incluye DocPress, Poppler, Pandoc y Tesseract con OCR en español e inglés. Para crear PDF usa Microsoft Edge. No necesitás Rust, Python ni Word. Windows puede mostrar un aviso porque el paquete no tiene firma digital.")}</p>
<h2>{t("Ask for a shorter copy","Pedí una copia más corta")}</h2><p>{t("Put a copy of your document in a new folder your agent can access. Try this request.", "Guardá una copia del documento en una carpeta nueva a la que pueda acceder tu agente. Probá con este pedido.")}</p>
<pre>{t("Use DocPress on chapter.pdf. Cut repetition, keep every definition and citation, and show me the changes before you export a new PDF.", "Usá DocPress con capitulo.pdf. Sacá las repeticiones, conservá las definiciones y citas, y mostrame los cambios antes de exportar un PDF nuevo.")}</pre>
<h2>Linux / WSL</h2>
<p>{t("DocPress 6.2 includes all 28 commands in one executable with the Cli-craft 0.4 agent contract. If you used DocPress 6.0 or 6.1, update the executable and skill and keep your projects. The guide lists the optional tools for PDF and OCR.", "DocPress 6.2 incluye los 28 comandos en un solo ejecutable con el contrato Cli-craft 0.4 para agentes. Si usabas DocPress 6.0 o 6.1, actualizá el ejecutable y la skill y conservá tus proyectos. La guía detalla los programas opcionales para PDF y OCR.")}</p>
<a href="{BASE}{t('get-started.md','get-started.es.md')}">{t("Read the full installation guide","Leer la guía completa")} →</a></section>"""


def example_steps():
    return [
        (t("Reproduce the edit", "Reproducí la edición"),
         t("Save chapter.md, plan.json and review.json in a new folder and run docpress init --source chapter.md, docpress apply --plan plan.json and docpress diff.",
           "Guardá chapter.md, plan.json y review.json en una carpeta nueva y ejecutá docpress init --source chapter.md, docpress apply --plan plan.json y docpress diff.")),
        (t("Check the reader’s answer", "Comprobá la respuesta del lector"),
         t("Confirm both versions retain 42 maps from the nineteenth century, then run docpress review-submit --review review.json and docpress export-md --output short.md.",
           "Confirmá que ambas versiones conservan 42 maps from the nineteenth century y ejecutá docpress review-submit --review review.json y docpress export-md --output short.md."))
    ]


def example():
    files = "".join(f'<a download href="{BASE}example/{f}">{f}</a>' for f in ["chapter.md","plan.json","review.json"])
    return f"""<section class="intro"><div><p class="eyebrow">{t("Worked example","Ejemplo paso a paso")}</p>
<h1>{t("What changed in the catalog?","¿Qué cambió en el catálogo?")}</h1><p class="lede">{t("Here we tighten one sentence without dropping which collection it describes, how many maps it holds, or when they were made.", "Acá acortamos una oración sin perder de qué colección habla, cuántos mapas tiene ni de qué siglo son.")}</p></div>{image("review","",eager=True)}</section>
{sample()}
<section class="manual" id="files"><h2>{t("Reproduce the edit","Reproducí la edición")}</h2>
<p>{t("After setup, save these three files in a fresh folder with their original line endings, then open a terminal there with DocPress on PATH.", "Tras instalar DocPress, guardá estos tres archivos en una carpeta nueva sin alterar los saltos de línea y abrí ahí una terminal con DocPress en el PATH.")}</p>
<div class="files">{files}</div>
<pre>docpress init --source chapter.md
docpress apply --plan plan.json
docpress diff</pre>
<h3>{t("Check the reader’s answer","Comprobá la respuesta del lector")}</h3>
<p>{t("Ask how many maps the catalog holds and when they’re from. Both versions answer “42 maps from the nineteenth century”, and the review file logs that check for these exact hashes.", "Preguntá cuántos mapas contiene el catálogo y de qué época son. Ambas versiones responden “42 maps from the nineteenth century”, y la revisión deja asentada esa comprobación para estos archivos exactos.")}</p>
<pre>docpress review-submit --review review.json
docpress export-md --output short.md</pre>
<p>{t("Open short.md and short.md.audit.json to verify the output. This demo only covers one sentence; denser chapters often need every word, so always inspect the diff and fill out a new review template for each document.", "Abrí short.md y short.md.audit.json para verificar el resultado. Esta demo cubre una sola oración; en textos densos puede hacer falta cada palabra, así que siempre revisá el diff y completá una revisión nueva por documento.")}</p>
<a href="{prefix}commands/#review-template">{t("Review commands","Comandos de revisión")} →</a></section>"""


def commands():
    rows = []
    for name, spec in COMMANDS.items():
        params = []
        for key, param in spec["params"].items():
            value = " | ".join(param.get("allowed", [])) or param["type"]
            if "default" in param:
                value += " = " + param["default"]
            flag = key.replace('_', '-')
            params.append(f'<code>--{flag}{"*" if param.get("required") else ""} ({value})</code>')
        rows.append(f"""<article id="{name}" class="command"><h2><a href="#{name}">{name}</a></h2>
<div><p>{t(spec["summary"],ES[name])}</p>{" · ".join(params)}</div></article>""")
    return f"""<section class="reference"><p class="eyebrow">DocPress 6.2 · Cli-craft 0.4</p>
<h1>{t("Command reference","Referencia de comandos")}</h1>
<p class="lede">{t("Run the same commands on Windows, Linux and WSL. An asterisk marks required inputs.", "Usá los mismos comandos en Windows, Linux y WSL. El asterisco indica parámetros obligatorios.")}</p>
<pre>docpress schema --fields command --limit 20 --max-bytes 2048
docpress schema init
docpress capabilities
docpress init --source chapter.md --dry-run</pre>
<p>{t("Pass JSON with --stdin or --params, bound output with --format json|ndjson, --fields, --items-path, --result-file and strict --max-bytes. On Windows use the commands in the portable ZIP guide.", "Pasá JSON con --stdin o --params, y acotá la salida con --format json|ndjson, --fields, --items-path, --result-file y --max-bytes estricto. En Windows usá los comandos de la guía del ZIP portátil.")} <a href="{prefix}install/">{t("Installation","Instalación")}</a></p>
<div class="files"><a href="{BASE}docpress.json">docpress.json</a><a href="{BASE}SKILL.md">SKILL.md</a></div><br>
<label hidden>{t("Filter commands","Filtrar comandos")}<input type="search" id="filter" placeholder="export-pdf"></label>
<p hidden id="empty" role="status">{t("No matches. Try another command or parameter.","Sin resultados. Probá con otro comando o parámetro.")}</p>
{"".join(rows)}</section>"""


def feature_list():
    return t([
        "Extractive document compression without paraphrasing or rewriting",
        "28 typed commands in a single standalone Rust executable",
        "Input support for PDF, DOCX, EPUB, HTML, Markdown and plain text",
        "Export to PDF, DOCX, HTML and Markdown with SHA-256 JSON audit trail",
        "Protected spans and caution-span checks for quotes, citations, numbers, code and tables",
        "Optional Tesseract OCR for scanned PDFs (English and Spanish bundled on Windows x64)",
        "Portable Windows x64 ZIP with DocPress, Poppler, Pandoc and Tesseract",
        "Cli-craft 0.4 agent contract: RFC 9457 JSON errors with semantic exit codes (0-6), NDJSON, --items-path, --result-file and strict --max-bytes budgets",
        "Runs locally with no API key required"
    ], [
        "Compresión extractiva de documentos sin parafrasear ni reescribir",
        "28 comandos tipados en un único ejecutable nativo en Rust",
        "Lectura de PDF, DOCX, EPUB, HTML, Markdown y texto plano",
        "Exportación a PDF, DOCX, HTML y Markdown con auditoría JSON y hashes SHA-256",
        "Protección de fragmentos y verificación de citas, definiciones, números, código y tablas",
        "OCR opcional con Tesseract para PDF escaneados (español e inglés incluidos en Windows x64)",
        "ZIP portátil para Windows x64 con DocPress, Poppler, Pandoc y Tesseract",
        "Contrato Cli-craft 0.4 para agentes: errores RFC 9457 JSON con códigos semánticos (0-6), NDJSON, --items-path, --result-file y presupuesto estricto --max-bytes",
        "Ejecución local sin clave de API"
    ])


def howto_node(url, name, desc, steps):
    return {
        "@type": "HowTo",
        "@id": url + "#howto",
        "name": name,
        "description": desc,
        "inLanguage": lang,
        "step": [
            {"@type": "HowToStep", "position": idx, "name": step_name, "text": step_text}
            for idx, (step_name, step_text) in enumerate(steps, start=1)
        ]
    }


def page(path, name, title, desc, body):
    route = prefix + path
    url = URL + route[len(BASE):]
    english, spanish = URL + path, URL + "es/" + path
    target = OUT / route[len(BASE):] / "index.html"
    target.parent.mkdir(parents=True, exist_ok=True)
    urls.append((url, english, spanish))
    brand_header = f'<a class="brand" href="{prefix}"><img src="{ASSETS}favicon.svg" width="34" height="34" alt="">DocPress</a>'
    brand_footer = f'<a class="brand" href="{prefix}"><img src="{ASSETS}favicon.svg" width="26" height="26" alt="">DocPress</a>'
    current = 'aria-current="page"'
    nav = "".join(f'<a href="{prefix}{p}" {current if p == path else ""}>{label}</a>' for p,label in zip(PAGES[1:],names[1:]))
    links = "".join(f'<a lang="{l}" href="{BASE}{sub}{path}" {current if lang==l else ""}>{l.upper()}</a>' for l,sub in [('en',''),('es','es/')])
    og_image = f"{URL}assets/share-{lang}.jpg"
    og_alt = t("DocPress 6.2: extractive document compression CLI and agent skill",
               "DocPress 6.2: CLI y skill de compresión extractiva de documentos")
    graph = [
        {"@type": "TechArticle" if path else "WebPage",
         "@id": url + "#webpage",
         "url": url,
         "name": title,
         "headline": title,
         "description": desc,
         "inLanguage": lang,
         "dateModified": DATE_MODIFIED,
         "isPartOf": {"@id": URL + "#website"},
         "about": {"@id": URL + "#app"},
         "author": {"@id": URL + "#author"},
         "primaryImageOfPage": {"@type": "ImageObject", "url": og_image, "width": 1200, "height": 630}},
        {"@type": "WebSite",
         "@id": URL + "#website",
         "url": URL,
         "name": "DocPress",
         "alternateName": "doc-compression-skill",
         "description": t("Extractive document compression CLI and agent skill in Rust for PDF, DOCX, EPUB, HTML, Markdown and plain text.",
                          "CLI en Rust y skill para agentes de compresión extractiva de documentos PDF, DOCX, EPUB, HTML, Markdown y texto plano."),
         "inLanguage": ["en", "es"],
         "publisher": {"@id": URL + "#author"}},
        {"@type": "Person",
         "@id": URL + "#author",
         "name": "Federico Clavero",
         "alternateName": "erwin-rs",
         "url": "https://github.com/erwin-rs",
         "sameAs": ["https://github.com/erwin-rs"]},
        {"@type": "SoftwareApplication",
         "@id": URL + "#app",
         "name": "DocPress",
         "alternateName": "docpress",
         "softwareVersion": "6.2.0",
         "applicationCategory": "UtilitiesApplication",
         "operatingSystem": ["Windows x64", "Linux", "WSL"],
         "url": URL,
         "downloadUrl": ZIP,
         "license": REPO + "/blob/master/LICENSE",
         "author": {"@id": URL + "#author"},
         "isAccessibleForFree": True,
         "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
         "featureList": feature_list()},
        {"@type": "SoftwareSourceCode",
         "@id": URL + "#source",
         "name": "DocPress",
         "codeRepository": REPO,
         "programmingLanguage": "Rust",
         "version": "6.2.0",
         "license": REPO + "/blob/master/LICENSE",
         "author": {"@id": URL + "#author"},
         "targetProduct": {"@id": URL + "#app"}}
    ]
    if path == "":
        graph.append(howto_node(
            url,
            t("From source to study copy with DocPress", "Del original a la copia de estudio con DocPress"),
            t("Shorten a PDF, Word or Markdown document without rewriting using DocPress and your AI agent.",
              "Acortá un documento PDF, Word o Markdown sin reescribirlo usando DocPress y tu agente de IA."),
            home_steps()
        ))
        graph.append({
            "@type": "FAQPage",
            "@id": url + "#faq",
            "inLanguage": lang,
            "mainEntity": [
                {"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": a}}
                for q, a in home_faq()
            ]
        })
    else:
        home_url = URL if lang == "en" else URL + "es/"
        graph.append({
            "@type": "BreadcrumbList",
            "@id": url + "#breadcrumb",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": names[0], "item": home_url},
                {"@type": "ListItem", "position": 2, "name": name, "item": url}
            ]
        })
        if path == "install/":
            graph.append(howto_node(
                url,
                t("Try the DocPress Windows x64 sample", "Probá el ejemplo de DocPress en Windows x64"),
                t("Extract the portable Windows ZIP, run the sample demo and connect your AI agent.",
                  "Extraé el ZIP portátil de Windows, ejecutá la demo y conectá tu agente de IA."),
                install_steps()
            ))
        elif path == "example/":
            graph.append(howto_node(
                url,
                t("Reproduce the DocPress extractive edit", "Reproducí la edición extractiva de DocPress"),
                t("Run init, apply, diff, review-submit and export-md on the 14-to-9-word example.",
                  "Ejecutá init, apply, diff, review-submit y export-md sobre el ejemplo de 14 a 9 palabras."),
                example_steps()
            ))
    schema = {"@context": "https://schema.org", "@graph": graph}
    target.write_text(f"""<!doctype html>
<html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="google-site-verification" content="{GSC_META_TOKEN}">
<title>{escape(title)}</title><meta name="description" content="{escape(desc)}">
<meta name="author" content="Federico Clavero">
<meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1">
<meta name="theme-color" content="#fcf8ef">
<link rel="canonical" href="{url}"><link rel="alternate" hreflang="en" href="{english}">
<link rel="alternate" hreflang="es" href="{spanish}"><link rel="alternate" hreflang="x-default" href="{english}">
<link rel="sitemap" type="application/xml" href="{BASE}sitemap.xml">
<link rel="alternate" type="text/plain" href="{BASE}llms.txt" title="DocPress LLM overview">
<link rel="alternate" type="text/plain" href="{BASE}llms-full.txt" title="DocPress full LLM documentation">
<meta property="og:title" content="{escape(title)}"><meta property="og:description" content="{escape(desc)}">
<meta property="og:type" content="website"><meta property="og:url" content="{url}">
<meta property="og:locale" content="{t("en_US","es_AR")}"><meta property="og:locale:alternate" content="{t("es_AR","en_US")}"><meta property="og:site_name" content="DocPress">
<meta property="og:image" content="{og_image}"><meta property="og:image:type" content="image/jpeg">
<meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{escape(og_alt)}">
<meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="{escape(title)}">
<meta name="twitter:description" content="{escape(desc)}"><meta name="twitter:image" content="{og_image}">
<meta name="twitter:image:alt" content="{escape(og_alt)}">
<link rel="preload" href="{ASSETS}fraunces.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="{ASSETS}source-sans-3.woff2" as="font" type="font/woff2" crossorigin>
<link rel="icon" type="image/svg+xml" href="{ASSETS}favicon.svg">
<link rel="stylesheet" href="{ASSETS}vendor/animate.min.css">
<link rel="stylesheet" href="{ASSETS}vendor/hover-min.css">
<link rel="stylesheet" href="{ASSETS}vendor/aos.css">
<link rel="stylesheet" href="{ASSETS}vendor/magic.min.css">
<link rel="stylesheet" href="{ASSETS}vendor/csshake.min.css">
<link rel="stylesheet" href="{ASSETS}vendor/loading.min.css">
<link rel="stylesheet" href="{ASSETS}vendor/transition.min.css">
<link rel="stylesheet" href="{ASSETS}vendor/splitting.css">
<link rel="stylesheet" href="{ASSETS}style.css">
<link rel="stylesheet" href="{ASSETS}vendor/hyper-motion.css">
<script type="application/ld+json">{json.dumps(schema,ensure_ascii=False)}</script>
<script defer src="{ASSETS}vendor/aos.js"></script>
<script defer src="{ASSETS}vendor/splitting.min.js"></script>
<script defer src="{ASSETS}vendor/vanilla-tilt.min.js"></script>
<script defer src="{ASSETS}vendor/confetti.browser.js"></script>
<script defer src="{ASSETS}vendor/particles.js"></script>
<script defer src="{ASSETS}vendor/rough-notation.iife.js"></script>
<script defer src="{ASSETS}site.js"></script>
<script defer src="{ASSETS}vendor/hyper-motion.js" data-theme="docpress"></script></head>
<body><div class="wrap"><header>{brand_header}<div class="nav"><nav>{nav}</nav><div class="langs">{links}</div>
<a class="github" aria-label="GitHub" href="{REPO}"><span>GitHub</span>{GITHUB}</a></div></header>
<main>{body}</main><footer>{brand_footer}<a href="{REPO}">GitHub</a><a href="{REPO}/releases/latest">v6.2.0</a>
<a href="{BASE}SKILL.md">SKILL.md</a><a href="{BASE}llms.txt">llms.txt</a><a href="{REPO}/blob/master/LICENSE">MIT</a></footer></div></body></html>""",encoding="utf-8")


urls = []
for lang in ["en", "es"]:
    prefix = BASE + t("", "es/")
    names = t(["Home","Install","Example","Commands"], ["Inicio","Instalación","Ejemplo","Comandos"])
    metadata = [
        (t("DocPress | Shorten PDFs and Word documents with an AI agent","DocPress | Acortá documentos PDF y Word con tu agente de IA"),
         t("Use DocPress to remove repeated passages, compare edits and export a shorter PDF, DOCX or Markdown file. Download the Windows x64 ZIP.", "Usá DocPress para eliminar repeticiones, comparar cambios y exportar una versión breve en PDF, DOCX o Markdown. Descargá el ZIP para Windows x64.")),
        (t("Install DocPress on Windows x64 or Linux | Agent setup","Instalá DocPress en Windows x64 o Linux | Guía para agentes"),
         t("Copy the DocPress agent setup prompt or download the portable Windows ZIP. Run the included demo without installing Python, Rust or Microsoft Word.", "Copiá el prompt para instalar DocPress con tu agente o descargá el ZIP portátil de Windows. Probá el ejemplo sin instalar Python, Rust ni Word.")),
        (t("DocPress example | Review an extractive edit from 14 to 9 words","Ejemplo de DocPress | Revisá una edición de 14 a 9 palabras"),
         t("Reproduce one DocPress edit with the source, plan and review files. Check that the shortened sentence preserves the number of maps and their date.", "Reproducí una edición con el original, el plan y la revisión. Comprobá que el texto breve conserva la cantidad de mapas y la fecha.")),
        (t("DocPress CLI reference | Commands and parameters","CLI de DocPress | Comandos y parámetros"),
         t("Search 28 DocPress commands for extraction, OCR, exact edits, review and export. See required parameters and defaults from the embedded manifest.", "Consultá los 28 comandos de DocPress para extracción, OCR, edición, revisión y exportación. Buscá parámetros y valores predeterminados del manifiesto."))
    ]
    for path, label, (title, desc), content in zip(PAGES,names,metadata,[home,install,example,commands],strict=True):
        page(path,label,title,desc,content())

sitemap_entries = "".join(
    f'  <url>\n'
    f'    <loc>{url}</loc>\n'
    f'    <lastmod>{DATE_MODIFIED}</lastmod>\n'
    f'    <xhtml:link rel="alternate" hreflang="en" href="{en}"/>\n'
    f'    <xhtml:link rel="alternate" hreflang="es" href="{es}"/>\n'
    f'    <xhtml:link rel="alternate" hreflang="x-default" href="{en}"/>\n'
    f'  </url>\n'
    for url, en, es in urls
)
(OUT / "sitemap.xml").write_text(
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" '
    'xmlns:xhtml="http://www.w3.org/1999/xhtml">\n'
    f'{sitemap_entries}'
    '</urlset>\n',
    encoding="utf-8"
)
(OUT / "robots.txt").write_text(
    "User-agent: *\n"
    "Allow: /\n\n"
    "User-agent: Googlebot\n"
    "Allow: /\n\n"
    "User-agent: Google-Extended\n"
    "Allow: /\n\n"
    "User-agent: Bingbot\n"
    "Allow: /\n\n"
    "User-agent: OAI-SearchBot\n"
    "Allow: /\n\n"
    "User-agent: ChatGPT-User\n"
    "Allow: /\n\n"
    "User-agent: GPTBot\n"
    "Allow: /\n\n"
    "User-agent: PerplexityBot\n"
    "Allow: /\n\n"
    "User-agent: ClaudeBot\n"
    "Allow: /\n\n"
    "User-agent: Claude-SearchBot\n"
    "Allow: /\n\n"
    "User-agent: Claude-User\n"
    "Allow: /\n\n"
    "User-agent: anthropic-ai\n"
    "Allow: /\n\n"
    "User-agent: Applebot\n"
    "Allow: /\n\n"
    "User-agent: Applebot-Extended\n"
    "Allow: /\n\n"
    f"Sitemap: {URL}sitemap.xml\n",
    encoding="utf-8"
)
(OUT / "llms-full.txt").write_text("\n\n".join((OUT / f).read_text(encoding="utf-8") for f in ["llms.txt","get-started.md","SKILL.md","docpress.json"]), encoding="utf-8")
(OUT / ".nojekyll").touch()
