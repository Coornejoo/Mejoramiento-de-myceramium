# Mejoramiento de Mycelarium (Mycelarium 2D)

Diseño técnico y especificación ejecutable de un videojuego 2D subterráneo de automatización orgánica, simulación de redes miceliales y gestión ecológica sin *game over*, construido en **Rust + Bevy 0.20**.

## Documento Principal
- **[PROMPT.md](./PROMPT.md)** — Prompt maestro completo con arquitectura híbrida de 3 capas (suelo, grafo logístico `O(|V| + |E|)` y shaders WGSL con HDR Bloom), fórmulas matemáticas de presión/flujo (*Poiseuille*, *Physarum*, Ley de Kleiber y *Michaelis-Menten*), las 5 mecánicas diferenciadoras, reglas de balanceo y especificación detallada de la **Fase 1 ("El Juguete Vivo")** lista para ejecutar.

## Stack Objetivo
- **Motor:** Rust (Edition 2024) + `bevy 0.20` + `bevy_egui 0.43`
- **Configuración en vivo:** `assets/balance.toml` (`serde` + `toml`, recargable con `F5` y panel `F12`)
- **Vista y Tono:** Corte lateral 2D (`2400 x 1800 px`, zoom/pan libre) + automatización orgánica sin muerte permanente
