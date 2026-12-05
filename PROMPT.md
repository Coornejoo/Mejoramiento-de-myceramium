# Prompt Maestro — Mycelarium 2D (Automatización Orgánica en Rust + Bevy)

> Copia y pega este documento completo (o úsalo como especificación de contexto) para construir el videojuego desde cero por fases jugables.

---

## Contexto y Objetivo

Construye un videojuego 2D subterráneo en **Rust + Bevy 0.20** inspirado en *Mycelarium*, pero con mayor profundidad sistémica, automatización real por flujo/presión y rejugabilidad, evitando la monotonía de los juegos incrementales tradicionales.

### Decisiones de Diseño Confirmadas
- **Vista:** Corte lateral 2D subterráneo (*Side-View Cross-Section*): arriba se ve el bosque vivo, clima y árboles creciendo; abajo se ven los estratos geológicos, rocas, acuíferos y la red de micelio.
- **Tono:** Automatización orgánica **sin *game over*** (70% *Shapez / Mini Motorways* + 30% terrario ecológico). Ningún fallo borra progreso ni destruye la partida: la falta de energía o el invierno únicamente **hibernan** ramas lejanas (color grisáceo, flujo `0`) hasta que se restaura la presión.
- **Motor y Stack:** Rust (Edition 2024), `bevy = "0.20"`, `bevy_egui = "0.43"`, `serde` (`derive`) y `toml = "1"`. Bajo consumo de RAM, `FixedUpdate` a `30 Hz` para simulación determinista y cero dependencias innecesarias.
- **Controles base:**
  - **Trazado (Nodos y Arcos estilo *World of Goo / Mini Motorways*):** Clic izquierdo y arrastrar desde cualquier nodo existente para previsualizar una curva orgánica de Bézier y soltar para crear un nodo `Union` / `Extractor` (si cae sobre un depósito) o conectar a la raíz de un `Arbol` en superficie. No puede atravesar roca dura sin cepa especializada.
  - **Poda:** Clic derecho sobre una arista para podarla con **reembolso del 80%** de biomasa (`N`).
  - **Cámara:** Mapa en corte lateral de `2400 x 1800 px` con *zoom* suave (rueda del ratón) y desplazamiento libre (`WASD` o arrastrar con botón central).

---

## 1. Arquitectura Técnica Híbrida (3 Capas)

No acoples la geometría orgánica a la simulación logística. Separa el sistema en tres capas:

1. **Mapa de Suelo (`soil.rs`, actualización lenta / por demanda):**
   - Grid discreto (`150 x 112` celdas de `16 px`, cubriendo `2400 x 1800 px`).
   - Cada celda guarda `estrato`, `dureza`, `humedad`, `pH` y si es roca obstáculo (generado con ruido determinista propio para evitar dependencias extra).
   - 6–8 depósitos finitos iniciales de Agua (`W`) y Nitrógeno (`N`) distribuidos en los estratos.
   - Renderizado mediante textura de datos (`Rgba8Unorm`) con paleta oscura terrosa/pizarra para que la red brille encima, resaltando depósitos activos.
2. **Red Logística (`network.rs`, Grafo Dirigido en `FixedUpdate` a `30 Hz`):**
   - Grafo `G = (V, E)` en un `Resource` con complejidad `O(|V| + |E|)`.
   - **Nodos:** `{ pos, tipo: Raiz | Union | Extractor | Arbol, stock (W, N, C), volumen, profundidad, hibernado }`.
   - **Aristas:** `{ u, v, length, diameter, flow, control_points_bezier, is_calcified, hibernated }`.
3. **Capa Visual HDR (`render.rs` + `assets/shaders/hypha.wgsl`):**
   - `Camera2d` con **HDR + `Bloom`** nativo de Bevy (`LinearRgba > 1.0` en pulsos de nutrientes y setas).
   - Cada arista genera una malla `TriangleStrip` sobre su curva cúbica de Bézier con grosor proporcional a `diameter` (regenerando malla solo cuando el diámetro cambie significativamente).
   - `Material2d` en WGSL con *uniforms* (`flow`, color de recurso dominante, flag `hibernated`):
     - `blanco/azul`: Agua (`W`)
     - `ámbar dorado`: Glucosa (`C`)
     - `cian`: Nitrógeno (`N`)
     - `violeta`: Minerales (`M`)
     - `gris opaco`: rama hibernada
   - Animación en GPU de paquetes luminosos con `fract(uv.x * densidad - time * flow)` y bordes suaves SDF.

---

## 2. Economía de Recursos y Modelo Matemático

### Los 4 Recursos
| Recurso | Rol Sistémico | Fuente | Sumidero |
| :--- | :--- | :--- | :--- |
| **Agua (`W`)** | Presión hidrostática / turgencia para empujar solutos y perforar suelo compacto. | Bolsas freáticas (finitas) y filtración de lluvia. | Evaporación superficial, expansión y dilución de toxinas. |
| **Glucosa (`C`)** | Energía metabólica operativa de la red. | **Trueque micorrízico con árboles** (sostenible) + humus inicial finito. | Mantenimiento basal de aristas (*upkeep*) y bombeo contra gravedad. |
| **Nitrógeno (`N`)** | Biomasa estructural y moneda de intercambio con árboles. | Vetas orgánicas profundas, hojarasca e insectos/plagas digeridos. | Construcción de nodos/aristas/setas y entrega a árboles para recibir `C`. |
| **Minerales (`M`)** | Catalizador Tier 2+ (sílice, calcio, metales). | Roca dura disuelta con enzimas ácidas. | Blindaje/calcificación de autopistas sin fugas, válvulas y micotoxinas. |

### Fórmulas de Simulación y Balanceo (Todas parametrizadas en `assets/balance.toml`)

1. **Presión nodal (con gravedad en corte lateral):**
   $$P_u = \frac{S_u}{V_u} + P_{\text{bomba}}(u) - \rho g \cdot \text{profundidad}_u$$

2. **Flujo discreto por arista con cuello de botella (*Poiseuille* acotado):**
   $$Q_e = \operatorname{clamp}\left(\frac{k_f \cdot D_e^2}{L_e}(P_u - P_v), \; -Q_{\max}(D_e), \; Q_{\max}(D_e)\right), \qquad Q_{\max}(D_e) = c_q D_e^2$$

3. **Auto-refuerzo de autopistas (*Physarum polycephalum*):**
   Las venas con tráfico alto se engrosan solas en rizomorfos; las ociosas se atrofian salvo que se calcifiquen con `M`:
   $$\frac{dD_e}{dt} = \alpha \frac{|Q_e|^{1.8}}{K^{1.8} + |Q_e|^{1.8}} - \mu D_e$$

4. **Mantenimiento metabólico sublineal (Ley de Kleiber — premia refactorizar hacia un *Main Bus*):**
   $$U_{\text{glucosa}}(e) = k_m \cdot L_e \cdot D_e^{0.75}$$

5. **Producción de Glucosa por árbol (Saturación de *Michaelis-Menten*, evita recursos infinitos en 1 árbol):**
   $$C_{\text{salida}} = C_{\max}(\text{copa}) \cdot \frac{\text{Flujo}_{N,W}}{K_m + \text{Flujo}_{N,W}}$$

6. **Reglas de Balanceo Obligatorias:**
   - **Zero Softlock:** La raíz primaria tiene un subsidio mínimo basal (`+1.0 C/s`) y la poda devuelve `80%` de `N`.
   - **Sin inflación artificial de clicker:** El costo por metro de hifa en un estrato es fijo (`L * dureza`); la dificultad escala por distancia, gravedad y dureza geológica.
   - **Telemetría en vivo:** `assets/balance.toml` recargable con `F5` y panel de debug/balanceo `F12` en `bevy_egui` con sliders en tiempo real y gráfica de `C`.

---

## 3. Las 5 Mecánicas Diferenciadoras (Diseño Completo)

1. **Mercado Micorrízico con Árboles:** Intercambio `W + N -> C` con dilema mutualista (hacer crecer la copa para mayor techo `C_max`) vs. parásito (drenar savia rápido matando el árbol).
2. **Defensa Logística Automatizada:** La sobrepresión en venas sin blindar causa fugas de `C` que atraen nemátodos (estilo contaminación en *Factorio*). Válvulas septales aíslan ramas rotas y hongos carnívoros (*Pleurotus*) convierten las plagas en granjas automáticas de `N`.
3. **Hibridación Genética Modular (3 Loci):** Cruce por anastomosis combinando `[Enzima de Captación] + [Tejido Vascular] + [Cuerpo Fructífero]` con *trade-offs* reales de metabolismo/pH (nunca simples upgrades de `+10%`).
4. **Ciclos Estacionales:** Primavera (lluvia/exceso `W`), Verano (pico `C` + evaporación superficial), Otoño (esporulación + hojarasca `N`), Invierno (árboles en dormancia `C -> 0`, prueba de baterías con **Bulbos Esclerocios**).
5. **Bio-terraformación y Estratos Profundos:** 4 estratos (Humus → Arcilla → Caliza/Cavernas → Basalto/Raíz del Árbol Madre) y prestigio ecológico (*Sucesión Forestal*) evaluado por **caudal sostenible en invierno** ($Q_{\text{inv}}$), no por acumulación AFK:
   $$E_a = \left\lfloor \left(\frac{Q_{\text{inv}}}{Q_{\text{base}}}\right)^{0.65} \cdot \left(1 + 0.2 \cdot A_{\text{sanos}}\right) \cdot B_{\text{estrato}} \right\rfloor$$

---

## 4. Hoja de Ruta por Cortes Verticales (Vertical Slices)

Cada fase debe compilar limpia, pasar `cargo test` y ser 100% jugable antes de pasar a la siguiente.

### Fase 1 — "El Juguete Vivo" *(Implementar primero)*
Estructura de archivos en `src/`:
- `src/main.rs`: `App`, plugins (`DefaultPlugins`, `EguiPlugin`, `Material2dPlugin<HyphaMaterial>`), `FixedUpdate` a `30 Hz`.
- `src/balance.rs` + `assets/balance.toml`: carga/recarga (`F5`) de todas las constantes físicas y económicas.
- `src/soil.rs`: grid `150x112` (16 px), 3 estratos iniciales (humus, arcilla, caliza), rocas obstáculo, 6–8 depósitos finitos de `W` y `N`, render de textura de datos.
- `src/network.rs`: grafo lógico, cálculo de presión/flujo, refuerzo *Physarum*, upkeep $D^{0.75}$, extracción, trueque Michaelis-Menten con árboles e hibernación sin *game over*.
- `src/input.rs`: drag & drop desde nodos con preview Bézier, validación de rocas y costo en `N`, poda con clic derecho (`+80% N`), zoom/pan de cámara.
- `src/render.rs` + `assets/shaders/hypha.wgsl`: `TriangleStrip` por arista + shader WGSL de pulsos HDR + `Bloom` en `Camera2d`.
- `src/world_surface.rs`: cielo degradado, línea de superficie y 2 árboles fractales procedurales (L-System simple): uno joven activo y uno seco que reverdece y gana copa conforme recibe `W + N` y genera `C`.
- `src/ui.rs`: HUD minimalista (`W`, `N`, `C` y tasas) + panel `F12` en `bevy_egui` con sliders de `Balance` y gráfica en vivo de `C`.

**Verificación obligatoria de Fase 1:**
- Tests unitarios en `src/network.rs`: conservación de masa en flujo entre 2 nodos, *clamp* por capacidad $D^2$ y saturación correcta de Michaelis-Menten.
- `cargo test` y `cargo build` sin errores ni *panics* al abrir la ventana.

### Fase 2 — Invierno y Órganos Logísticos
- Ciclo de 4 estaciones con lluvia/nieve visual arriba.
- **Bulbo Esclerocio** (almacén de invierno) y **Corazón Osmótico** (bomba contra gravedad).

### Fase 3 — Estratos Duros, Plagas y Automatización
- Extracción ácida de Minerales (`M`) y calcificación de rizomorfos.
- Fugas por sobrepresión → nemátodos + **Ganglio Válvula** lógico + cepas *Litófaga* y *Carnívora*.

### Fase 4 — Hibridación, Árbol Madre y Audio Generativo
- Cámara de anastomosis (3 ranuras genéticas), rescate del **Árbol Madre** en estrato profundo y audio ambiental en escala pentatónica reactivo al caudal.

---

## Instrucción de Ejecución
Empieza creando el proyecto Cargo e implementando **únicamente la Fase 1 completa**, compilando y verificando cada módulo de forma incremental hasta dejar `cargo test` en verde y un prototipo visualmente atractivo y jugable con `cargo run`.
