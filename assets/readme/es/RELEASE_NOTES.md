## Actualizaciones más pequeñas

Las actualizaciones ahora descargan solo lo que ha cambiado en lugar de toda la imagen de disco, y la propia imagen de disco es aproximadamente una cuarta parte más pequeña.

## Más rápido

Escribir en el prompt ya no espera al disco: las compleciones, el historial de comandos y los colores de los comandos se preparan en segundo plano. Las teclas llegan a un programa incluso mientras inunda el terminal de salida, y la salida de texto simple vuelve a ser tan rápida como antes de la 1.0.10. Cambiar de pestaña requiere menos trabajo, y las pestañas de agente ya no reconstruyen una conversación con cada palabra de una respuesta larga ni con cada línea de un comando en ejecución.

## Menos memoria

Todos los terminales comparten una única caché de glifos con una cuarta parte de su tamaño anterior. Las ventanas ocultas y tapadas devuelven su memoria gráfica, el panel de Git se crea solo al abrirlo, y se liberan las ventanas de un espacio de trabajo que lleva 15 minutos sin mostrarse. Las conversaciones de los agentes conservan menos vistas terminadas.

## Más fiable

Los programas ya no pueden congelar Tapa ni hacer que se cierre inesperadamente con imágenes, glifos registrados o modelos 3D: los archivos y las imágenes se cargan en segundo plano con un límite de tiempo, y las animaciones, los glifos y los modelos se mantienen dentro de límites de memoria. Los espacios de trabajo se guardan 30 segundos después de un cambio, no solo al salir de Tapa, y un estado guardado que no se puede leer se aparta en lugar de sobrescribirse. Los archivos de ajustes dañados de los agentes ya no se restablecen, y una segunda instancia de Tapa ya no se apropia de las solicitudes de contraseña SSH de la primera. Cuando una parte de Tapa falla en segundo plano, la pestaña afectada termina limpiamente y el error queda anotado en el registro.
