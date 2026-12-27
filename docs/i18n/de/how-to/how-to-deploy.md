---
title: "Anleitung: In der Produktion bereitstellen"
description: "Deklaratives Deployment mit dem Schlüsselwort environment und dem Befehl vox deploy für OCI-kompatible Containerisierung."
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# Anleitung: In die Produktion deployen

Erfahren Sie, wie Sie Ihre Vox-Anwendung mit deklarativen Umgebungen, dem Befehl `vox deploy` und Fly.io für konfigurationsfreie Deployments paketieren und bereitstellen. Die vollständige Befehlssyntax und die Zielkonfigurationen finden Sie in der [CLI-Referenz zu `vox deploy`](../reference/cli-vox-deploy.md).

## Der goldene Pfad: Von null in die Produktion

Das Vorzeige-Produkterlebnis von Vox besteht darin, in weniger als 10 Minuten von einem leeren Verzeichnis zu einer bereitgestellten Anwendung zu gelangen.

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

Dieser goldene Pfad garantiert den schnellsten Iterationszyklus für einen Solo-Entwickler beim Erstellen von Webanwendungen.

## Deklarative Umgebungen

Sie können Ihre Deployment-Umgebung direkt in Ihren `.vox`-Dateien mithilfe von `environment`-Blöcken definieren. Damit können Sie ein Basis-Image, Systempakete, Umgebungsvariablen, freigegebene Ports und mehr angeben.

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> Der Befehl **`npx tsx server.ts`** ist eine **Legacy- / Opt-in-Node-Lane**. Die TypeScript-Codegenerierung erzeugt **`server.ts`** nur, wenn **`VOX_EMIT_EXPRESS_SERVER=1`** zur Build-Zeit gesetzt ist; der Standard-Produktpfad ist das **generierte Axum**-Binary plus **`vox-client.ts`** für HTTP-Endpunkte. Siehe [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md).

### Bare-Metal-Provider (systemd)

Für Anwendungen, die direkt auf Linux-Servern ohne Docker ausgeführt werden, setzen Sie `base` auf `"bare-metal"`, und Vox generiert eine systemd-`.service`-Datei anstelle eines Dockerfiles:

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

Das Ausführen von `vox build` erzeugt eine `server.service`-Datei, die für die Bereitstellung mit `systemctl enable` und `systemctl start` bereitsteht.

Vox verwendet diese Blöcke automatisch, um angepasste OCI-kompatible Dockerfiles oder systemd-Dienstdateien zu generieren.

## 1. Registry-Authentifizierung

Bevor Sie Images in eine private Registry pushen, authentifizieren Sie sich mit `vox login`:

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

Anmeldedaten werden in `~/.vox/auth.json` gespeichert. Beim Ausführen von `vox deploy` authentifiziert sich die CLI vor dem Pushen automatisch bei der konfigurierten Registry.

> [!TIP]
> Für CI/CD-Pipelines übergeben Sie das Token über stdin:
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. Bereitstellen mit `vox deploy`

Die einfachste Möglichkeit, Ihre Anwendung bereitzustellen, ist der Befehl `vox deploy`. Dieser übernimmt das Erstellen Ihres Container-Images, die Authentifizierung bei der Registry und das Pushen.

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

Dann ausführen:
```bash
vox deploy --target fly
```

`vox deploy --target fly` automatisch:
1. Erkennt Ihre lokale `flyctl`-Installation und -Authentifizierung.
2. Paketiert die Anwendung mit dem lokalen Vox-Compiler und der Toolchain.
3. Stellt automatisch auf Fly.io mit Ihrem konfigurierten Anwendungsnamen bereit.

Alternativ für traditionelle containerbasierte Deployments:
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

Dann ausführen:
```bash
vox deploy --target container
```

`vox deploy --target container` führt automatisch Folgendes aus:
1. Erkennt Ihre Container-Laufzeit (Podman bevorzugt, Docker als Fallback)
2. Erstellt das OCI-Image
3. Authentifiziert sich bei Ihrer Registry mit den Anmeldedaten aus `vox login`
4. Taggt und pusht das Image

## 3. Manuelle Paketierung

Wenn Sie lieber selbst bauen, kann Vox ein OCI-Container-Image erstellen:

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. Persistenter Speicher

Da Vox SQLite für die Datenschicht und das Dauerhaftigkeitsjournal verwendet, stellen Sie bei der Bereitstellung als Container sicher, dass Sie ein persistentes Volume mounten.

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**Zugehörige Referenz**:
- [Fullstack-Artefakte](../reference/ref-syntax.md) — Rust-first-Container vs. Express `server.ts`.
- [CLI-Referenz](../reference/cli.md) — Alle Optionen für `vox container` und `vox deploy`.
- [Laufzeit-Erklärung](../explanation/expl-actors-workflows.md) — Die Laufzeitumgebung verstehen.

