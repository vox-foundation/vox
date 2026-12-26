---
title: "Guía práctica: Desplegar en producción"
description: "Despliegue declarativo utilizando la palabra clave environment y el comando vox deploy para la contenerización compatible con OCI."
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# Guía práctica: desplegar en producción

Aprende a empaquetar y desplegar tu aplicación Vox usando entornos declarativos, el comando `vox deploy` y Fly.io para despliegues sin configuración. Para ver la sintaxis completa del comando y las configuraciones de destino, consulta la [referencia de la CLI de `vox deploy`](../reference/cli-vox-deploy.md).

## El camino dorado: de cero a producción

La experiencia de producto insignia de Vox consiste en pasar de un directorio vacío a una aplicación desplegada en menos de 10 minutos.

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

Esta ruta dorada garantiza el ciclo de iteración más rápido para un desarrollador en solitario que crea aplicaciones web.

## Entornos declarativos

Puedes definir tu entorno de despliegue directamente en tus archivos `.vox` mediante bloques `environment`. Esto te permite especificar una imagen base, paquetes del sistema, variables de entorno, puertos expuestos y más.

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> El comando **`npx tsx server.ts`** es una **vía de Node heredada / de activación opcional**. La generación de código de TypeScript emite **`server.ts`** solo cuando se establece **`VOX_EMIT_EXPRESS_SERVER=1`** en tiempo de compilación; la ruta predeterminada del producto es el binario **Axum generado** más **`vox-client.ts`** para los endpoints HTTP. Consulta [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md).

### Proveedor Bare Metal (systemd)

Para aplicaciones que se ejecutan directamente en servidores Linux sin Docker, establece `base` en `"bare-metal"` y Vox generará un archivo `.service` de systemd en lugar de un Dockerfile:

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

Ejecutar `vox build` generará un archivo `server.service` listo para su despliegue con `systemctl enable` y `systemctl start`.

Vox utilizará automáticamente estos bloques para generar archivos Dockerfile compatibles con OCI o archivos de servicio systemd personalizados.

## 1. Autenticación del registro

Antes de subir imágenes a un registro privado, autentícate con `vox login`:

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

Las credenciales se almacenan en `~/.vox/auth.json`. Cuando ejecutes `vox deploy`, la CLI se autenticará automáticamente con el registro configurado antes de hacer push.

> [!TIP]
> Para pipelines de CI/CD, pasa el token a través de stdin:
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. Despliegue con `vox deploy`

La forma más sencilla de desplegar tu aplicación es usando el comando `vox deploy`. Esto se encarga de construir tu imagen de contenedor, autenticarse en el registro y subirla.

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

Luego ejecuta:
```bash
vox deploy --target fly
```

`vox deploy --target fly` automáticamente:
1. Detecta tu instalación local y autenticación de `flyctl`.
2. Empaqueta la aplicación usando el compilador y la cadena de herramientas locales de Vox.
3. Se despliega automáticamente en Fly.io usando el nombre de aplicación configurado.

Como alternativa, para despliegues tradicionales basados en contenedores:
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

Luego ejecuta:
```bash
vox deploy --target container
```

`vox deploy --target container` automáticamente:
1. Detecta tu entorno de ejecución de contenedores (preferiblemente Podman, Docker como alternativa)
2. Construye la imagen OCI
3. Se autentica con tu registro usando las credenciales de `vox login`
4. Etiqueta y sube la imagen

## 3. Empaquetado manual

Si prefieres compilar por tu cuenta, Vox puede construir una imagen de contenedor OCI:

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. Almacenamiento persistente

Dado que Vox utiliza SQLite para la capa de datos y el registro de durabilidad, asegúrese de montar un volumen persistente si lo despliega como contenedor.

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**Referencia relacionada**:
- [Artefactos fullstack](../reference/ref-syntax.md) — contenedores Rust-first frente a `server.ts` de Express.
- [Referencia de la CLI](../reference/cli.md) — Todas las opciones de `vox container` y `vox deploy`.
- [Explicación del entorno de ejecución](../explanation/expl-actors-workflows.md) — Comprensión del entorno de ejecución.

