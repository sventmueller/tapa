## Agentes

- En una pestaña de Claude, /mcp abre la vista de MCP y un /config sin más abre los ajustes, ahora que Claude Code ofrece ambos por sí mismo; los nombres largos en las ventanas de los agentes se ajustan en lugar de cortarse.
- Una sesión de Claude reanudada conserva la hora propia de cada entrada, una sesión de Claude renombrada vuelve tras reiniciar, y un inicio fallido de Claude muestra su error una sola vez.
- Una pestaña de Codex u OpenCode rebobinada vuelve tras reiniciar con su propio agente, y la lista de sesiones para reanudar muestra cada conversación una sola vez.
- Un error de OpenCode se muestra una sola vez y ya no ofrece iniciar sesión en Claude.

## Editor

- Mayúsculas-Tab reduce un nivel la sangría de las líneas que toca en un único paso de deshacer, de modo que Mayúsculas-Tab deshace Tab; Intro aplica sangría tras las palabras que abren un bloque, y las que lo cierran vuelven a la profundidad de su inicio.
- Escribir con varios cursores se deshace igual que escribir con uno, y un doble espacio en el código ya no se convierte en un punto.
- Un archivo se abre con el cursor al principio; un archivo que no puede leerse tal cual, como uno en Latin-1, indica por qué se abre en solo lectura, y la barra de un archivo modificado o eliminado fuera de Tapa mantiene sus botones en el borde derecho.
- Al cerrar con cambios sin guardar en un solo archivo, la pregunta nombra ese archivo y ofrece «Guardar».

## Archivos

- El panel Archivos indica «No se ha encontrado la carpeta» cuando su carpeta se renombra o se elimina, y la vuelve a mostrar en cuanto regresa; una carpeta sin permiso de lectura lo indica.
- Los archivos que Git sigue ya no aparecen como ignorados cuando una regla de exclusión los abarca.
- Un doble clic mantiene un archivo en su propia pestaña, y en los idiomas que se escriben de derecha a izquierda las flechas de las carpetas apuntan en la dirección correcta.

## Terminal, pestañas y Git

- Un clic en la línea de las líneas ocultas de un bloque de comandos plegado lo despliega, y la barra de un bloque de comandos ya no tapa el comando.
- Tras reiniciar con espacios de trabajo restaurados, los clics en la barra de pestañas llegan a la pestaña bajo el puntero.
- Tras un cambio de rama rechazado, el panel Git vuelve a mostrar la rama actual.

## Espacios de trabajo remotos

- El diálogo de conexión indica que Git y los demás programas del proyecto se ejecutan en el servidor en cuanto lo permitas.

## Seguridad

- El JSON se lee con serde_json 1.0.157, que corrige dos vulnerabilidades publicadas al analizar entradas no fiables (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
