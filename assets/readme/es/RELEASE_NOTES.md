## Seguridad

En un espacio de trabajo que no es de confianza, Git ya no ejecuta un programa indicado en los ajustes de un submódulo que `.gitmodules` no menciona, y los ajustes de un repositorio ya no pueden hacer que Tapa lea gigabytes. Tapa ahora lee los archivos `.git` de un repositorio exactamente como lo hace Git.

## Correcciones

Cambiar el tamaño de una ventana mientras el historial está desplazado hacia atrás ya no hace que Tapa se cierre inesperadamente. Un programa que envía más de 64 KB al portapapeles ya no deja allí una parte cortada; Tapa ignora la solicitud entera. Iniciar sesión en Codex, o en un servidor MCP a través de Codex, ahora indica si ha funcionado, y una lista abierta de servidores MCP muestra el nuevo estado. Si algo falla mientras Tapa pregunta por archivos sin guardar, la ventana permanece abierta en lugar de cerrarse sin la pregunta. Se ha corregido un caso poco frecuente en el que el terminal mostraba brevemente una pantalla anterior tras desplazarse o cambiar el tamaño.

## Más fiable

Un error mientras Tapa procesa un mensaje de un agente ya no termina una sesión de Codex u OpenCode. Los errores en segundo plano ahora van al registro del sistema, donde Console.app los muestra, en lugar de perderse. Un cambio en la ventana de ajustes se aplica una vez en lugar de dos.
