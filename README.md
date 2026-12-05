# Mycelarium 2D

Videojuego 2D subterráneo de automatización orgánica, simulación de redes miceliales y gestión ecológica sin *game over*, construido en **Rust (Edition 2024) + Bevy 0.20 + bevy_egui 0.43**.

## Características Implementadas (Fases 1–4)
- **Simulación Física y Logística (`O(|V| + |E|)` a `30 Hz`):**
  - Presión nodal con gravedad en corte lateral (`2400 x 1792 px`, 3 estratos: *Humus*, *Arcilla*, *Caliza*).
  - Flujo discreto de *Poiseuille* acotado por $c_q D^2$ con conservación estricta de masa en 4 recursos (`W`, `N`, `C`, `M`).
  - Auto-refuerzo/atrofia vascular *Physarum polycephalum*, mantenimiento sublineal *Kleiber* ($D^{0.75}$) y trueque *Michaelis-Menten* con árboles.
  - Economía sin *game over* ni bloqueos suaves: subsidio basal en `Raiz`, colchón protegido de `28 N`, poda al `80%`, goteo renovable `15%` en depósitos agotados, reciclaje de hojarasca e hibernación reversible.
- **Ciclo Estacional, Órganos y Defensas:**
  - 4 estaciones (*Primavera*, *Verano*, *Otoño*, *Invierno*) con partículas climáticas y dormancia invernal.
  - Órganos construibles: **Bulbo Esclerocio** (batería `3.2x`), **Corazón Osmótico** (bomba profunda con `C`), **Válvula Septal** (aislamiento automático de plagas) y **Hongo Carnívoro (*Pleurotus*)** (convierte nemátodos en `+18 N`).
  - Minerales (`M`) para calcificar autopistas sin atrofia ni fugas por sobrepresión.
- **Genética 3-Loci y Árbol Madre:**
  - Cámara de Anastomosis (`[G]`) con 3 loci de *trade-offs* reales (incluyendo **Cepa Litófaga** para perforar roca dura).
  - Despertar de la **Raíz del Árbol Madre** en *Caliza* y ritual de **Sucesión Forestal** ($E_a$).
- **Arte, Shaders HDR, Audio y UX:**
  - 23 sprites HD transparentes procesados con [agent-sprite-forge](https://github.com/0x0funky/agent-sprite-forge) + shader WGSL (`assets/shaders/hypha.wgsl`) con pulsos HDR y `Bloom`.
  - Audio generativo pentatónico reactivo al caudal (`pw-cat` / `aplay` con degradación silenciosa), partículas HDR, control de tiempo (`|| / 1x / 2x / 3x`), regla de estratos, objetivos, menú `ESC`, guardado/carga en `saves/partida.toml`, recarga en vivo (`F5`) y telemetría (`F12`).

## Controles
- **Clic izq. + arrastrar desde nodo:** Trazar hifa / crear Extractor o Nodo / conectar a Árbol
- **Clic izq. sobre nodo:** Evolucionar nodo `Union` al órgano elegido (`[2]..[6]`) o conmutar `Valvula`
- **Clic der. sobre hifa:** Podar (`+80% N`)
- **Teclas `1`–`6`:** `Union`, `Esclerocio`, `Corazon Osmotico`, `Calcificar (12 M)`, `Valvula`, `Carnivoro`
- **`G` / `F12` / `F5` / `M` / `ESC`:** Genética / Panel Balance / Recargar `balance.toml` / Mute / Pausa
- **Rueda / `WASD` o Clic central / `C` / `Espacio` / `Alt`:** Zoom / Cámara / Centrar / Pausa rápida / Ver reservas de depósitos

## Ejecución y Pruebas
```bash
cargo test
cargo run
```

Especificación de diseño original en [PROMPT.md](./PROMPT.md).
