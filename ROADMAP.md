# Hoja de ruta

## Regla de la persona (5 de diciembre de 2026)

Meta: que YA! Design sea la aplicación de maquetación (DTP), ilustración y composición de
imágenes más completa y potente. Desde ahora **no se agregan ni se cambian herramientas ni
opciones hasta que la persona las pida expresamente**. Los «Pendiente» de esta hoja quedan como
notas y solo se hacen cuando se pidan; un mensaje sin un pedido concreto no basta para empezar
uno. Lo que ya existe se mantiene como está.

Los modos llegan después de Pixel, con la misma ventana que el resto: la barra de herramientas y
las opciones de la herramienta a la izquierda, y las capas a la derecha. Su orden (el de la barra
y el de los atajos ⌃1…⌃9), como lo pidió la persona el 30 de noviembre de 2026: Draw, Form, Pixel,
Trace, Board, Chart, Graph, Pack y Stitch.

## Trace — vectorizado de imágenes (hecho)

Motor propio (src/trace.rs) y modo en la barra (⌃4), con las herramientas Selección, Vectorizar
imagen, Mano y Zoom.

- Cualquier imagen del documento (la elegida, o la más grande de la página); en Trace, abrir o
  colocar una imagen la deja lista para vectorizar.
- Tipos de imagen: Logotipo, Ilustración, Dibujo a tinta, Líneas (centro del trazo), Foto
  detallada, Foto en póster y Personalizado.
- Contorno (zonas de color) o línea central (dibujos a tinta y bocetos, con su grosor medido).
- Color (k-means en L*a*b*), grises, blanco y negro (umbral automático de Otsu o a mano), o las
  muestras del documento como paleta.
- Detalles, suavizado de curva, esquinas e ignorar manchas; filtro bilateral y de mediana que
  quitan el ruido sin ablandar los bordes.
- Quitar el fondo alrededor o todo ese color, automático o tomado en la imagen.
- Superponer trazados (sin rendijas: cada zona pasa un píxel bajo las de encima), fusionar zonas
  del mismo color, agrupar por color y contornos de cómic.
- Degradados encontrados en la imagen: las zonas donde el color pasa poco a poco de un tono a otro
  son un solo trazado con su degradado lineal o radial de varios colores (no franjas); hasta 256
  colores planos aparte.
- Cada borde entre dos zonas se ajusta una sola vez y lo comparten las dos: nunca quedan huecos.
- Bordes a la décima de píxel: los píxeles suaves de cada borde de la imagen dicen dónde pasa de
  verdad, y la curva se coloca ahí (en un círculo de prueba, error medio 0,21 px frente a 0,32 px
  por las esquinas de los píxeles). Tipo «Copia fiel»: muchos colores, cada detalle, poco
  suavizado. La vista previa da la fidelidad del trazado frente a la imagen (en %).
- Vista previa al momento: antes y después con divisoria, solo el trazado, o las curvas sobre la
  imagen; trazados, nodos y colores contados; lista de colores para cambiar o fusionar.
- «Vectorizar» deja las curvas agrupadas sobre la imagen (que se oculta), listas en Draw.

## Graph — diagramas (hecho)

Motor propio (src/graph.rs) y modo en la barra (⌃7), con las herramientas Selección, Diagrama,
Enlace, Texto, Mano y Zoom. Su marco se ajusta a sus ideas (sin margen), queda elegido con
Selección al crearlo y se elige con un clic dentro de él.

- Seis tipos que se ordenan solos: mapa mental (ramas equilibradas a los dos lados), organigrama
  y árbol (árbol ordenado por niveles, cada jefe centrado sobre su equipo), diagrama de flujo
  (por capas, con decisiones en rombo, bucles que vuelven por un lado, flechas y etiquetas),
  radial (anillos, cada rama una cuña) y red (por fuerzas, los nodos movidos a mano se quedan).
- Interactivos: Tab añade un hijo, ↩ un hermano, ⌫ borra, las flechas recorren el diagrama,
  ⌥ con flecha cambia el orden, escribir reemplaza el texto; arrastrar un nodo sobre otro lo
  cuelga de él y entre sus hermanos lo reordena; plegar y desplegar ramas; enlaces entre nodos.
- Cada nodo crece con su texto y el diagrama se reorganiza al momento.
- Estilo: temas de color, formas por tipo de nodo, líneas curvas, en ángulo o rectas, flechas,
  tipo de letra, tamaño y separaciones; la forma y el color de cada nodo.
- Desde texto: un esquema con sangrías (y «A -> B: etiqueta») se convierte en diagrama, y el
  diagrama en esquema.
- Conectores con aspecto propio: cada línea recta, en codo o curva, con punta al inicio y al
  final (flecha, flecha abierta, círculo, cuadrado, rombo o barra, las mismas de Draw), continua,
  de guiones o de puntos, con su color y grosor; invertir su sentido.
- Compatibles con los demás modos: cada diagrama es un objeto del documento en Draw, Form y Pixel
  (se mueve, escala, imprime y exporta, también a SVG con texto real); con la Selección, doble
  clic en un nodo escribe en él. «Convertir en objetos» deja cada nodo como un grupo con su
  forma y su texto (se editan los dos), las líneas como conectores con puntas de verdad y las
  etiquetas con su fondo.

## Chart — gráficos de datos (hecho)

Motor propio (src/chart.rs) y modo en la barra (⌃6), con las herramientas Selección, Gráfico,
Texto, Mano y Zoom. Su marco se ajusta a lo que muestra (título, ejes, leyenda) salvo que tenga
fondo o borde, queda elegido con Selección al crearlo y se elige con un clic dentro de él.

- Dieciséis tipos: columnas, barras, líneas, áreas, circular, anillo, dispersión, burbujas,
  radial, mixto (columnas, líneas y áreas con segundo eje), cascada, embudo, histograma (con
  línea de Pareto), cajas y bigotes, cotizaciones (velas) y rectángulos (treemap).
- Agrupadas, apiladas o al 100 %; espacio entre barras y grupos, esquinas redondeadas, un color
  por categoría; líneas rectas, suaves o en escalones, grosor y marcadores; valores que faltan
  como hueco, cero o unidos.
- Ejes: mínimo, máximo e intervalo automáticos o fijos, divisiones menores, escala logarítmica,
  orden inverso, cuadrículas, marcas, títulos y etiquetas giradas (o automáticas).
- Números: número, moneda, porcentaje o científico, decimales, miles, coma o punto decimal,
  unidades (miles, millones) y texto antes y después.
- Etiquetas de datos (valor, porcentaje, categoría, serie) dentro, fuera, al centro o en la
  base; en los circulares, líneas guía y etiquetas separadas para que no se pisen.
- Sectores: ángulo inicial, sentido, separarlos, sacar uno, tamaño del hueco y total en el
  centro. Cascada con totales y líneas de unión; histograma con intervalos automáticos o a mano.
- Cada serie: nombre, color, forma y eje en los mixtos, línea de tendencia (lineal, logarítmica,
  exponencial, potencial, polinómica, media móvil, con ecuación y R²) y barras de error.
- Título, subtítulo, leyenda arriba, abajo o a un lado, diez paletas, tipo de letra y tamaño.
- «Datos del gráfico»: una tabla flotante; pegar una tabla de una hoja de cálculo (tabuladores,
  punto y coma o comas), copiar, filas ⇄ columnas.
- Compatibles con los demás modos: cada gráfico es un objeto (su relleno y trazo son su fondo y
  borde) que se mueve, escala, imprime y exporta (SVG con texto real); «Convertir en objetos» lo
  deja como formas, líneas y marcos de texto editables en Draw, Form y Pixel.

## Board — tablas (hecho)

Sustituye a la antigua herramienta Tabla (su código se quitó). Antes se llamaba «Tabla». Modo en
la barra (⌃5) con Selección, Celdas, Texto, Mano y Zoom; sus documentos nuevos son de Form
(src/tablemode.rs, src/formulas.rs).

- «Crear tabla…» (paleta o Insertar ▸ Tabla…): General (nombre, columnas, filas), Opciones (filas
  de cabecera y cuántas, repetirlas, no dividir la tabla en varios Lienzos; si se divide, sigue en
  las páginas siguientes) y Estilos (ocho predefinidos).
- Paleta: eliminar tabla; insertar filas arriba o abajo y columnas a la izquierda o a la derecha
  (tantas como celdas elegidas); eliminar filas y columnas; combinar y dividir celdas; Tamaño con
  altura, altura óptima y filas iguales, y ancho, ancho óptimo y columnas iguales; opciones y
  estilo (colores de cabecera, filas alternas, fondo, líneas, margen interno).
- Celdas: un clic elige una, arrastrar o ⇧clic elige varias; doble clic escribe en ella sobre el
  Lienzo (Retorno baja, Tab avanza). Cada celda guarda texto, una fórmula, una imagen o un
  gráfico (lo copiado, o un gráfico de datos).
- Fórmulas de hoja de cálculo en español: =A1+B2, rangos, SUMA, PROMEDIO, MIN, MAX, CONTAR,
  CONTARA, PRODUCTO, REDONDEAR, ABS, RAIZ, POTENCIA, ENTERO, RESIDUO, PI, SI, Y, O, CONCATENAR;
  errores #REF!, #DIV/0!, #NOMBRE?, #VALOR!, #CICLO!; las referencias siguen a sus celdas al
  insertar o borrar filas y columnas.

## Hecho el 29 de noviembre de 2026 (además de Board)

- Transformar: punto de referencia gráfico (esquinas, lados y centro) y transformar la selección
  entera o cada objeto desde su propio punto.
- Duplicación avanzada: cada copia suma la misma transformación (mover, girar, escalar, inclinar,
  reflejar), en el Lienzo (⌘J repite lo último hecho a la copia) o desde Transformar.
- «Matriz de repetición» (antes Repetición avanzada): su punto de referencia se ajusta a guías,
  objetos y nodos; escala por copia en radial, cuadrícula y simetría.
- Grosor del trazado en el Lienzo con un tirador, para todos los trazados (borde rugoso,
  motivos, caligrafía, grosor variable, pinceles); los «+» del grosor variable, apartados de la
  línea.
- Trazados de hasta tres líneas (color, grosor, guiones y separación de cada una), dentro, en el
  centro o fuera.
- Esquinas de rectángulo: ninguna, redondeada, festoneada, biselada, inserción y elegante.
- Texto artístico y de párrafo con todos los rellenos y trazados en sus letras.
- Cajas de texto enlazadas: se ve la línea de una a la siguiente al elegirlas.
- Color y Muestras en una paleta (secciones Color y Muestras); «+» junto al Hex añade el color a
  Muestras; las muestras que usa la selección llevan una marca; la misma paleta (al lado del
  objeto) para los pasos de un degradado, que se añaden con un «+» junto a su línea.
- Máscara de recorte ▸ Crear y Liberar en el menú contextual.
- Graph y Chart: sus objetos y los demás se eligen y modifican en su propio modo; sin halo azul
  alrededor de las formas, solo sus tiradores.
- Casillas de números con flechas ▲▼ al pasar el puntero (⇧ ×10, ⌥ ÷10, se mantienen pulsadas).
- Nada se sale de su paleta ni de su ventana: la comprobación YADESIGN_TEST=overflow recorre
  todos los modos, herramientas, paletas y ventanas y lista lo que no cabe.

## Pack — embalajes y cajas (hecho)

Motor propio (src/pack.rs) y modo en la barra (⌃8), con
Selección, Envase, Texto, Marcos de imagen, Formas y figuras, Mano y Zoom; sus documentos nuevos
son de Form.

- Trece plantillas paramétricas: cajas de solapas invertidas y rectas, caja de envío, caja con
  tapa (base y tapa), bandeja, almohada, sobre, bolsa de papel con fuelles, caja de cerillas
  (cajón y funda), pirámide y caja poligonal de n lados, cilindro y los cinco sólidos platónicos.
- Medidas interiores o exteriores, material (cartulina blanca o kraft, microcanal, cartón gris) y
  su grosor, solapas, pegado; el troquel se rehace al cambiar cualquier medida.
- Corte (continuo, unido en líneas seguidas), hendido (discontinuo), zonas de pegado, sangrado,
  nombres de las caras y medidas; Corte y Hendido son tintas planas del documento.
- Pestañas de pegado automáticas en sólidos, pirámides y prismas: se buscan las aristas que se
  juntan al plegar.
- Vista 3D: la caja plegada con el diseño de la página en sus caras, que se gira con el puntero y
  se pliega y despliega paso a paso.
- Exportar el troquel solo: PDF vectorial con las tintas planas Corte y Hendido, DXF (capas CORTE,
  HENDIDO y SANGRADO) y SVG; «Convertir en objetos».

## Stitch — bordados (hecho)

Motor propio (src/stitch.rs) y modo en la barra (⌃9), con
Selección, Puntadas, Texto, Formas y figuras, Dibujo, Mano y Zoom; sus documentos son de Draw y la
página es el bastidor.

- Cualquier objeto del Lienzo se borda (un clic con Puntadas o «Convertir en bordado»): formas,
  logotipos agrupados, dibujos y textos con cualquier fuente instalada o activa (también las de
  YA! Font); una imagen se autodigitaliza con Trace (colores, fondo sin bordar, detalle).
- Puntadas: relleno tatami (ángulo, densidad, largo, desfase entre filas), satén (ancho del
  trazo o propio, grosor variable incluido) y corrido (sencillo o triple), con refuerzo,
  compensación de tirón, remates y el contorno de los rellenos; puntadas manuales importadas.
- Diseño: puntadas, colores, saltos y cortes, tamaño, hilo y tiempo; bastidores habituales;
  cambios de hilo y cortes donde hacen falta.
- Vista de hilo real (sombra, volumen y brillo) y simulación puntada a puntada con la aguja.
- Archivos para bordadoras: DST (Tajima), PES y PEC (Brother), JEF (Janome) y EXP (Melco), que
  también se importan.

## Pendiente (repaso del 30 de noviembre de 2026)

- Pack: brik (tejado a dos aguas), expositores y cajas con fondo automático; perforados.
- Stitch: VP3, XXX, U01 y TBF; monogramas y letras digitalizadas a mano; ordenar el diseño por
  colores para reducir cambios de hilo; recorridos por el borde en vez de saltos dentro de un
  relleno.
- Texto dentro de cualquier forma cerrada de Draw y Form: hoy se consigue agrupando forma y
  texto, como hace «Convertir en objetos».
- Graph, lo que aún falta: contenedores y calles (diagramas de flujo funcionales), saltos
  de línea donde dos conectores se cruzan, conectores pegados a puntos de cualquier forma de Draw
  y un tipo «Libre» para colocar los nodos a mano.
- Chart: abrir un CSV como datos, enlazar un gráfico a una tabla del documento, gráficos 3D,
  mapas y proyección solar.
- Plataformas: firmar los instaladores (abajo).

## Compatibilidad, color y efectos (hecho el 1 de diciembre de 2026)

- PDF nativo vectorial (src/pdfwrite.rs): trazados, degradados, textos como contornos, imágenes,
  capas como capas PDF (OCG), opacidad y modos de fusión (también los del relleno y del trazo);
  lleva dentro el documento editable. Otros editores vectoriales editan sus objetos.
- Abrir PDF ajenos y archivos AI como objetos editables (src/pdfread.rs, src/foreign.rs):
  capas, trazados, degradados, guiones, opacidad, fusión, máscaras de recorte, imágenes y texto
  artístico editable. Dibujos JSON de otros programas vectoriales. SVG con fusión y desenfoque.
- Pendiente: el formato CDR es cerrado; se avisa de guardarlo como PDF, SVG o AI.
- Modos de fusión para objeto, grupo, capa, relleno y trazo.
- Rueda de colores (armonías) con vista para daltonismo; a Muestras o como esquemas
  para Graph y Chart. Estilo muestra la paleta Color con Muestras; Muestras marca relleno y trazo.
- Trazos: ondas, zigzag, sierra, diamantes, barras, festones y espaciado; 13 tipos de esquina y
  esquinas elegidas una a una.
- Extrusión desde el borde del trazo, delante o detrás, base en %, con tiradores; 15 deformaciones
  (arco, abombar, bandera, ojo de pez, torcer...) con tiradores en el Lienzo.
- Graph: nodos donde se quiera (su rama y sus líneas los siguen), alineados a otros nodos, puntos
  de conexión, «Reporte o asesoría» con línea discontinua, puntas, guiones y rellenos de Draw.
- Chart: símbolos como relleno; guiones y puntas de Draw en las líneas.
- ⇧ al escalar: trazos, efectos, esquinas y contenido de grupos y máscaras en proporción.
- Plumilla caligráfica editable en el Lienzo; contenido de marcos elegible con un segundo clic.
- Pendiente: probar a mano la importación con más PDF reales (fuentes Type 3, mallas).

## Graph, Chart y Stitch (hecho el 1 de diciembre de 2026, segunda parte)

- Graph por categorías (Ideas y jerarquías, Procesos y proyectos, Niveles y conjuntos, Sistemas
  y datos) con diez tipos nuevos: bloques, DFD (procesos por su verbo, entidades, almacenes «D1»),
  Ishikawa (espina, categorías y causas), cuadro sinóptico con llaves, pirámide, embudo, Venn
  (un elemento unido a otro conjunto va en el cruce), entidad-relación (bandas, PK/FK, patas de
  gallo), UML (compartimentos, herencia con triángulo hueco) y Gantt (días, fases, avance, hitos,
  dependencias, fecha de inicio con meses y fines de semana; arrastrar una tarea cambia su día).
- Puntas nuevas en todos los modos: triángulo y rombo huecos, y las cinco cardinalidades ER.
- Graph con la Selección: un clic elige nodo o conector, el espacio vacío el diagrama entero; la
  herramienta Diagrama ya no crea nodos al deseleccionar. Sin halo: contorno de la forma con
  tiradores de Draw (tamaño, giro), «+» en los cuatro lados para nodos nuevos, texto como en Form
  (familia, tamaño, negrita, cursiva, color, alineación), trazo propio, el nodo inicial se mueve
  solo y las puntas tienen tamaño propio.
- Chart con la Selección: título, subtítulo, leyenda, etiquetas y títulos de ejes y etiquetas de
  datos se eligen y cambian uno a uno (texto, tamaño, color, negrita, mostrar) y los títulos y la
  leyenda se arrastran; una barra elige su serie y la leyenda su serie o categoría.
- Rueda de colores: armonía digital (RGB) o artística (RYB), compuesta y sombras; aplica los
  colores tal como se ven con cualquier «Vista».
- Stitch: vista previa en caché por zoom (redibujo rápido), dibujo simple al simular o arrastrar,
  y el paso del hilo (saltos) de donde termina a donde vuelve a empezar.
- Pendiente en Graph: calles y contenedores, saltos de línea en cruces, Gantt con recursos y ruta
  crítica, Venn con más de cuatro conjuntos proporcionales.

## Paletas ordenadas y coherentes (hecho el 2 de diciembre de 2026)

- Secciones y paletas con el chevrón a la derecha de su nombre: un clic las pliega y así se
  quedan. Las listas desplegables llevan el chevrón a la derecha y siguen abiertas hasta elegir o
  hacer clic fuera.
- Las opciones muestran solo las de la herramienta elegida. Formas y figuras: la lista de gráficos
  y los ajustes de cada figura, en la paleta y en el Lienzo, también al volver a elegirla
  (rectángulo y elipse por dos o tres puntos, esquinas; triángulo escaleno, isósceles o
  equilátero con ángulos y redondeo; polígono y estrella con lados o puntas, radios y redondeo;
  engranaje con dientes, círculos de cabeza, paso, holgura y raíz, y cara del diente).
- Fuera el Pincel vectorial (el ancho variable sigue en Trazado).
- Selección: Posición y tamaño (posición, tamaño, giro, inclinación y reflejos), Duplicación
  avanzada (Reflejar), Matriz de repetición (Ninguna, Radial, Cuadrícula, Simetría, Lineal),
  Agrupar y Desagrupar, Trazados (Combinar, Descombinar, Cerrar trazado, Invertir dirección),
  Geometría (Añadir, Sustraer, Intersección, Excluir, Dividir), Máscara de recorte (Crear,
  Liberar), Alinear y distribuir respecto al Lienzo o a los objetos, como grupo o uno a uno, y
  además Extruir y Efectos.
- Relleno (antes Degradado): rellenos apilables con su opacidad y fusión (15 modos) y la paleta
  Color con sus sistemas (RGB, CMYK, HSB, LAB, Gris) y las Armonías dentro. Trazado: todos los
  ajustes del trazo, trazos apilables con opacidad y fusión, Grosor variable y Pinceles en una
  sola lista. El primer relleno y el primer trazado siempre están en la lista.
- Todas las deformaciones en una lista (Arco … Embudo, Perspectiva), con controles en la paleta y
  en el Lienzo. Extruir rediseñado (tipos, color del fondo, luz y biselado).
- Cualquier forma o texto sirve de marco de imagen (menú contextual). Muestras: tinte (%) de las
  tintas planas. Pack: Ataúd, Corazón, Caja de leche, Caja trapezoidal con tapa, Caja ovoide,
  Caja curva y Estrella decorativa.
- Archivo › Combinar datos (CSV o TSV en los campos «Nombre» del texto; un documento con la página
  repetida por registro). Edición: Duplicación avanzada y Matriz de repetición (también en el
  menú contextual); los menús atenúan lo que no se puede usar; Desbloquear objeto y Mostrar
  objetos ocultos.
- Board: relleno y contorno por celda; tablas dentro del texto que viajan con él de marco en
  marco enlazado.
- Documentos nuevos en CMYK en todos los modos; líneas múltiples hacia dentro (sin ancho variable
  ni plumilla); Lienzo (antes Página) con «Recortar a la selección»; Recortar y Cuchilla cortan
  objetos e imágenes en Draw y Form; patrones de línea con esquinas iguales y Altura.
- SVG de otros programas: sus textos llegan como texto editable (cada línea, con sus tramos en su
  fuente, peso, cursiva, color, subrayado, espaciado y anclaje), sus trazados de recorte como
  máscaras de recorte y sus capas como capas.
- Pendiente: las tablas dentro del texto pasan enteras al marco siguiente (no se parten por
  filas).

## Pendientes resueltos (2 de diciembre de 2026, segunda parte)

- Pack: Ataúd de bandeja y tapa (holgura %) con paredes dobles
  plegadas hacia dentro y sin pegamento; Corazón (elipse inclinada, cortada y reflejada: forma e
  inclinación) y Huevo de base y tapa, cada una un tubo con dientes de pegado entre una tapa
  exterior y otra interior; Trapecio con largo y ancho distintos arriba y abajo, guardapolvos y
  hueco para el pulgar; Caja curva de solapas con los laterales en arco (curva en mm); Estrella
  de 3 a 12 puntas, su hondo y un agujero para colgarla; Leche con el alto del tejado, aleta
  biselada y esquinas redondeadas. Sus ajustes propios en «Medidas». El sangrado ya no dibuja
  curvas sueltas (la simplificación de la unión se hace contorno a contorno y se descarta si se
  sale).
- Stitch: relleno de motivos y corrido de motivos (12 motivos propios), relleno con dibujo
  («program split»: ladrillos, ondas, escamas, celosía, hexágonos, greca, cadenas, espigas) y
  sello tallado, aplicación (línea de colocación, parada, sujeción, parada, satén), orden
  optimizado (menos cambios de hilo y saltos sin cambiar el dibujo), las copias de la Matriz de
  repetición se bordan (y la Matriz dice cuántas puntadas suman), girar un objeto gira sus
  puntadas, texto en arco por ángulo y monogramas de dos o tres iniciales con siete marcos.
- Tablas dentro del texto: siguen fila a fila en el marco enlazado siguiente, con el encabezado
  otra vez si se repite; cada parte se elige y edita como en Board y lo editado vuelve a la tabla.
- Pendiente en Stitch: más formatos de máquina (VP3, XXX, U01, TBF, PMV); aquí siguen DST, PES,
  PEC, JEF y EXP.

## Pedidos del 5 de diciembre de 2026 (hechos el 6 de diciembre)

- Herramientas: fuera Transparencia (y las anidadas con ella), Línea caligráfica y los marcos de
  imagen rectangular y elíptico; sus opciones siguen en las propiedades del objeto elegido
  (efectos con tiradores en el Lienzo; «Caligrafía (Plumilla)» en la sección de trazo). Cuentagotas
  directo en la barra; «Borde rugoso» en el desplegable «Dibujo» tras «Línea»; las líneas de un
  trazo múltiple se reordenan.
- Relleno y Trazado dejan el objeto en modo de edición con sus tiradores; sus opciones no llevan la
  paleta Color: cualquier campo de color se elige con un clic y se edita en la paleta Color (sin
  ventanas emergentes de mezcla). En Pixel siguen pintando como antes.
- Malla: al elegir «Malla» el objeto muestra sus nodos (2 × 2 de partida); un clic en un nodo lo
  da a la paleta Color (mezcla o muestra), se arrastran para curvar el paso de los colores, doble
  clic añade una fila y una columna, Supr quita las del nodo (los bordes se quedan).
- Extrusión: caras opacas, en el orden de un sólido visto de frente y sin rendijas (pantalla y PDF);
  la cara delantera de las de «Adelante» es el propio objeto; nueva opción «Fondo sin relleno».
- Cuchilla recta o libre (opciones); Borrador (grosor, punta redonda o cuadrada, dureza e
  intensidad en imágenes; clic borra un punto, doble clic el objeto; entra en los grupos);
  Silueta (efecto vivo hacia fuera, dentro o al centro, pasos, desplazamiento, esquinas y colores
  del último paso); Cotas (paralela, horizontal, vertical, angular y segmento; puntos que se
  ajustan a los objetos y los siguen; unidades, escala, decimales, prefijo y sufijo, texto, puntas,
  grosor, separación y prolongación). Al mover objetos se ven las distancias a sus vecinos.
- Modo Code: QR, Data Matrix, PDF417, Aztec, MaxiCode, EAN-13/8, UPC-A/E, ISBN, ITF-14, GS1-128,
  Code 128/39/93, Codabar, ITF, 2 de 5, Code 11, MSI, POSTNET, PLANET y Pharmacode como objetos
  vectoriales vivos y editables, con vista previa antes de insertarlos, contenido de QR (web,
  correo, teléfono, SMS, Wi-Fi, vCard, ubicación), módulos y esquinas con estilo, fondo y margen;
  comprobados leyéndolos con el lector de códigos de macOS.
- Modo Math: fórmulas en sintaxis LaTeX compuestas como TeX (fracciones, raíces, índices,
  sumatorios, integrales, matrices, casos, acentos...), plantillas y símbolos, vista previa al
  escribir; son objetos vivos que cualquier modo usa.
- Modo AI: un asistente junto al documento que ve la página y la cambia con herramientas (formas,
  textos, códigos, fórmulas, cambiar, mover, borrar), cada cambio deshacible.
  Claude (Opus, Sonnet o Haiku 5.5) es el principal; también cualquier modelo compatible con
  OpenAI, incluso local. La clave va al llavero del sistema y nunca se muestra.
- Combinar datos: crear y editar la tabla, importar y guardar CSV, campos de texto,
  numeración (inicio, paso, dígitos, letras, prefijo y sufijo), número aleatorio (rango, sin
  repetir, sortear), imagen (en un marco, con encaje y carpeta) y código QR.
- Lienzo: recortar a los objetos o a la selección. Texto usado como marco de imagen: ⌘-clic elige
  la imagen. Motivos a lo largo del trazado: las copias se curvan con el trazado y se unen en las
  esquinas. Ningún elemento de las paletas y diálogos se sale (comprobado también a 1180 × 720).
- Android: el ratón informa de sus botones (winit 0.30 con un parche en vendor/winit), así el clic
  derecho abre el menú contextual en lugar de ser un toque.
- YA! Font: además de ver al momento las fuentes que activa, pegar sus glifos con su fuente y que
  YA! Font lea los documentos, YA! Design pide al sistema (CoreText) las fuentes que le faltan a
  un documento y YA! Font las ofrece en su ventana de fuentes que faltan.
- Al abrir la app solo están encendidos Draw, Form y Pixel; los demás modos los enciende la persona.

## Pedidos del 6 de diciembre de 2026 (hechos el 7 de diciembre)

- Barra de herramientas en este orden: Selección, Texto, Formas y figuras (con la pluma al lado),
  Relleno, Trazado, Recortar, Cotas (con Medir), Cuentagotas, Mano (con Zoom) y Lienzo.
- Rellenos y trazados con nombre («Relleno 1», «Trazado 1» los propios; doble clic los renombra),
  que se mueven en la lista también el propio; cada trazado tiene Desenfoque (entre Opacidad y
  Fusión). En Varias líneas, los guiones de cada línea se editan por separado.
- «Caligrafía (Plumilla)» va en Pinceles, debajo de «Uniforme»; fuera Costura y Punteado.
- Doble clic en un texto que lleva una imagen edita el texto; ⌘-clic, la imagen.
- Ajuste avanzado de la impresión (Tintas y tramas) y la ventana sin documentos (Recientes con
  barra de desplazamiento) sin elementos que se salgan.
- Motivos a lo largo del trazado: copias rígidas, sin deformarse en esquinas, vértices ni curvas.
- Con objetos elegidos y la herramienta Lienzo, los objetos siguen con sus tiradores.
- Malla con manejadores en sus nodos (bordes curvos); con un nodo de malla o de degradado elegido,
  ⌥ muestra un cuentagotas y un clic toma el color de debajo.
- Medir (anidada con Cotas): distancia y ángulo al momento, cruces con los objetos y «Convertir en
  cota». Cotas: los puntos se anclan al centro o al contorno de los objetos.
- «Página» pasa a «Lienzo» en toda la interfaz; barra de Lienzos entre los modos y el zoom (crear,
  borrar, ir a uno escribiéndolo o eligiéndolo, primero, anterior, siguiente y último).
- Descripciones convertidas en información emergente: las de herramientas, opciones, modos y
  paletas ya no se ven como texto; aparecen al dejar quieto el puntero, se quedan mientras no se
  mueve y se van al moverlo o al elegir. Breves (cuatro líneas como mucho) y sin nombrar programas.
- El modo Font quedó aplazado ese día; la persona lo volvió a pedir el 8 de diciembre y ya está
  hecho (ver abajo).

## Pedidos del 7 y 8 de diciembre de 2026 (hechos el 9 de diciembre)

- Impresión, Ajuste avanzado: Tintas y tramas en una fila por tinta (casilla, tinta, lineatura,
  ángulo y trama), para CMYK y las tintas planas, sin salirse.
- Pack: 12 cajas nuevas (fondo automático, fondo 1-2-3, americana, autoarmable, con asa,
  colgador, expositor, cono, porción de tarta, gema, explosiva y bolsa de compras).
- Esquinas de rectángulo: 10 adornos nuevos (cimacio, trébol, hoja, ojiva, arco, lóbulo, corona,
  cola de milano, escalera y concha) con su forma editable con un tirador redondo en el Lienzo y
  con «Forma» en las opciones.
- Motivos a lo largo del trazado: cuerda, encestado, greca, perlas, laurel, cremallera, alambre de
  espino, pespunte y ola, con sus colores editables («Color del trazado» conserva sus sombras).
- Lienzo maestro: «Maestro», «Ninguno», A-Maestro…, «Toda la configuración», «Tomar como Lienzo
  Maestro»; Guías: «Guías a todos los Lienzos». Iconos de página con + y − para nuevo y borrar.
- Los campos numéricos aceptan unidades escritas (5pc, 6pt, 5mm, 5cm, 1p6, 2′ 3″, 1m…); unidades
  nuevas Ciceros, Pies y pulgadas, Metros, Yardas y Pies; el documento tiene unidades General,
  Trazo y Texto (documento nuevo y Configuración del documento).
- Ajuste (modo Sencillo y Avanzado): cajas (bordes, esquinas, puntos medios,
  centros), trazados, intersecciones, nodos de esquina y suaves, puntos medios de líneas, centros
  de formas, centros de giro, líneas base, Lienzo, márgenes, guías, cuadrícula y sus líneas,
  alineación, nodos del mismo trazado, distancias iguales, perpendiculares, tangentes, máscaras y
  recortes, con el nombre de lo ajustado junto al punto. Cotas y Medir siguen ese ajuste.
- Quitada la herramienta Aplicar relleno (Relleno toma su icono); icono nuevo para Trazado.
- Cuentagotas: con selección, el objeto sigue editable con sus tiradores; sin selección, el
  puntero es un cuentagotas y el color tomado se arrastra a rellenos o trazados. ⌥ sobre un nodo
  de malla o de degradado: cuentagotas con cruz.
- Form: marco de texto automático en el documento nuevo (columnas, medianil y margen interno) que
  añade y quita Lienzos enlazados según el texto. Tablas dentro de marcos de texto: Celdas mantiene
  la edición del texto, la tabla se crea en el cursor al ancho de la columna, se pega (de YA! Design
  o como tabla HTML) y fluye de columna en columna y de marco en marco.
- Math: la fórmula se escribe y edita en el Lienzo (cursor, casillas, flechas,
  Tab), seis teclados (Básico, Matemática pura, Estadística, Física, Química con estructuras,
  Gráfica), Copiar como imagen, LaTeX o Typst, Guardadas, Mis teclas, y lectura de una imagen
  con el asistente de IA. Gráficas vivas: cartesianas, polares, paramétricas y superficies 3D.
- Modo Font: un Lienzo por glifo, métricas como guías, juegos de glifos, interletrado, vista
  previa, importar TTF/OTF/TTC y exportar TTF, OTF y WOFF (fontfile.rs).
- Modo Deck: presentaciones con zoom: vistas sobre el Lienzo con vuelo (duración,
  ritmo, giro, avance automático), proyección a pantalla completa y exportación a una página web.
- Android: se usan las fuentes del sistema (/system/fonts) para Math y los códigos; el teclado
  escribe y el botón derecho abre el menú contextual (parche en vendor/winit).

## Pedidos del 9 de diciembre de 2026 (hechos el mismo día)

- Orden de los modos: Draw, Form y Pixel (los que están activos al empezar), luego AI, Board,
  Chart, Code, Deck, Graph, Font, Math, Pack, Stitch y Trace (Board y Trace no estaban en la
  lista: van en su sitio alfabético). ⌃1…⌃9 siguen ese orden; los demás no tienen atajo.
- Maquetación y texto:
  - Notas al pie (al pie de la columna, con filete) y notas al final (tras el texto, con su
    título), con sus opciones (numeración, inicio, reinicio por Lienzo, antes/después del
    número, superíndice, estilo, filete, espacios). Se insertan, editan y eliminan.
  - Tabla de contenido desde estilos de párrafo (con niveles, relleno y número de Lienzo), que
    se actualiza.
  - Opciones de estilo de párrafo (todos los atributos de Carácter y Párrafo, «Basado en» y
    «Estilo siguiente») y de carácter (cada atributo marcado o no, «Basado en»). Un cambio de
    estilo llega a los estilos basados en él y a su texto, salvo lo cambiado a mano. Eliminar
    estilos no utilizados; importar estilos de texto de un DOCX, ODT, RTF o documento de
    YA! Design.
  - Listas con niveles (1.1, 1.2.1), aumentar y reducir nivel, reiniciar numeración.
  - Cuadrícula base (Documento › Cuadrícula base…, Ver › Cuadrícula base) y párrafos alineados
    con ella (todas las líneas o la primera).
  - Estilos anidados y estilos GREP en el párrafo; Buscar y reemplazar con GREP ($1…).
  - Bordes de párrafo, opciones de subrayado y tachado (grosor, desplazamiento, color, doble),
    resaltado, empezar en el Lienzo siguiente, impar o par.
  - Campos: número de Lienzo, número de Lienzos, fecha y título del documento.
  - Buscar fuente (las del documento, las que faltan) y reemplazarla en todo.
  - Hipervínculos (⌘K): se aplican al texto y quedan activos en los PDF exportados.
- Importar textos: Archivo › Abrir (documento nuevo de Form con su tamaño, márgenes, columnas,
  encabezado y pie en el Lienzo maestro y los Lienzos que haga falta) y Archivo › Colocar (en el
  cursor, en el marco elegido o en un marco nuevo que añade Lienzos) de DOCX/DOCM/DOTX, ODT/OTT,
  FODT, RTF y TXT. Sus estilos pasan a estilos de párrafo y de carácter de YA! Design (con
  «Basado en» y «Estilo siguiente», nombres de los estilos de serie en español), con lo que el
  estilo ya exista se puede traer con otro nombre, redefinir el del documento o usar el del
  documento. También: formato directo, listas con niveles, tablas (celdas combinadas,
  encabezados), imágenes, notas al pie y al final, saltos de página y de columna, tabulaciones
  con relleno, campos de número de página, hipervínculos y comillas tipográficas.
- Aún no: índice, referencias cruzadas, notas al margen, abarcar/dividir columnas, corrección
  ortográfica, control de cambios y editor de artículos.

## Pedidos del 9 de diciembre de 2026, segunda tanda (hechos el mismo día)

- YA! Font: el fallo era de YA! Design. La lista de estilos de la fila de fuente quedaba tapada
  para Accesibilidad por las filas siguientes y muchos botones no tenían nombre; ahora la fila de
  fuente se dibuja la última, los botones de icono llevan su nombre y un estilo elegido por
  Accesibilidad no se pierde si el menú se cierra a la vez. La causa principal (10 de diciembre):
  Craft Anything abre el programa suelto (target/debug/YADesign), sin identificador de app, y
  YA! Font busca la app `app.yadesign` (y, por compatibilidad, `app.presscraft`, su identificador
  con el nombre anterior); ahora YA! Design, abierto suelto en macOS, se vuelve a abrir desde un
  `YA! Design.app` junto a sí mismo. Probado en vivo: YA! Font aplica Georgia Bold.
- Los avisos rojos de egui («First use of widget ID…») que se veían en la compilación de
  depuración ya no se muestran (solo con YADESIGN_DEBUG_IDS) y se corrigió el choque de los
  selectores de alineación de las tablas.
- Tablas (Board y marcos de texto, con el mismo comportamiento):
  - Se crean arrastrando en el Lienzo con Celdas el área que ocuparán; luego aparece «Crear
    tabla». Un clic sin arrastrar muestra en las opciones de herramienta «Defina el área de la
    tabla, arrastrando el puntero.»
  - «Trazado de celda»: disposición de líneas (sin bordes, solo exterior,
    exterior y horizontales, exterior y todas las interiores, exterior sin cambiar las
    interiores) y «Definido por el usuario» (cada línea se pone o se quita con un clic), estilo
    de línea (continua, punteada, discontinua, raya y punto, doble, fina y gruesa…), color,
    anchura y márgenes internos con «Sincronizar»; para las celdas elegidas o toda la tabla.
  - Propiedades propias de cada celda: relleno, alineación horizontal y vertical, tipografía
    (fuente, estilo, tamaño y color), líneas y márgenes. Tipografía y alineación vertical de la
    tabla.
  - «Insertar tabla en el texto» abre primero «Crear tabla» (General, Opciones, Estilos); la
    tabla toma el ancho de la columna donde se crea (menos las sangrías) y nunca lo rebasa. Con
    la herramienta de texto, un clic en una celda escribe en ella y arrastrar elige celdas.
- Herramienta Relleno: patrón, textura, puntos y procedimental se editan sobre el objeto (mover,
  tamaño, giro; arrastrar coloca y orienta el motivo). Nuevos: 10 patrones, 8 texturas, 6
  formas de puntos y 8 procedimentales.
- Esquinas: fuera Elegante, Escalonada, Ondulada y Pétalo; el tirador de Concha (y de Dientes)
  cuenta repeticiones; nuevas: Muesca recta, Pestaña, Dientes, Voluta y Cúspide.
- «Crear contornos» pasa a Objeto (encima de «Contornear trazado») y al menú contextual;
  «Contornear trazado» deja un contorno limpio (sin solapes, bucles ni nodos sobrantes) y el
  relleno como otro objeto sin trazo.
- Las órdenes que no aplican a la selección aparecen desactivadas en los menús, el menú
  contextual y las opciones de Selección.
- Texto › Revisión (modo Form, primera opción): Ortografía (sugerencias, ignorar, añadir al
  diccionario, corregir todo), Revisión automática (subrayado ondulado), Sinónimos, Idioma,
  Contador de palabras, Corrección automática, Texto automático, Numeración de párrafos (por
  niveles de título), Numeración de renglones y Configuración de notas al pie. Usa los
  diccionarios de las suites ofimáticas instaladas o del sistema.
- Paleta Estilos en la barra Capas (Capas · Lienzos · Estilos), con Nuevo, Actualizar y Eliminar
  estilo de párrafo y de carácter; un estilo nuevo abre sus opciones (nombre, basado en) y se
  aplica al aceptar.
- Índices: tabla de contenido, índice alfabético (entradas marcadas en el
  texto, claves, separadores alfabéticos, entradas combinadas), de ilustraciones, de tablas, de
  objetos y definido por el usuario.
- Deck: las vistas se agrandan o reducen desde sus esquinas conservando la
  proporción (16:9, 16:10, 4:3, 3:2, 21:9, 1:1, 9:16 o personalizada) y se giran; transiciones
  vuelo, directa, fundido, fundido a negro y corte, con ritmo y alejamiento; opciones de la
  presentación (transición por omisión, barra, lista de vistas, zoom con el ratón, fondo) también
  en la página web exportada.
- Font: abrir y guardar TTF, OTF, WOFF, WOFF2, EOT, fuentes SVG, PostScript Type 1 y UFO.
- Abrir archivos de otros programas vectoriales: SVGZ, EMF y WMF, DXF, EPS/PS y ODG/FODG (como
  dibujos editables, con sus capas y textos). Aún no: VSDX y .sketch, que piden exportar a
  SVG o PDF.
- Guardar y Guardar como preguntan el tipo de PDF: PDF/X-4 (preimpresión, por omisión), PDF/A-3b o
  PDF 1.7; todos se siguen editando en YA! Design.

## Pedidos del 10 de diciembre de 2026 (hechos el 11 y 12 de diciembre)

- Tabla: la sección Tabla reúne Crear/Eliminar tabla, Filas de cabecera (con sus dos colores
  pequeños, como las Muestras), Repetir, No dividir, Filas alternas y Fondo; Opciones desaparece.
  Estilo solo tiene las muestras (16 de serie) y «Agregar estilo» (el de la tabla elegida, guardado
  en el documento; clic derecho: «Eliminar estilo»); sin Tipografía ni Tamaño. Propiedades de celda
  recoge lo de Celdas (bajo «Como la tabla») y lo de Tamaño (al final). Con Selección sobre una
  tabla no sale Efectos. Marcadores: pestañas grises A, B, C… y 1, 2, 3…,
  resaltadas con lo elegido, clic/⇧/arrastre para elegir, bordes para cambiar el tamaño, el círculo
  de la esquina elige y mueve la tabla, «=» y «||» añaden o quitan filas y columnas, y la flecha de
  cada pestaña abre su menú (insertar, eliminar, ordenar, ajustar). Las celdas combinadas se ven y
  se eligen como una sola.
- Guías: editor de líneas guía en una pestaña junto a Estilos (Objeto › «Editar líneas guía», al
  final, o «Editar guía» en el menú de una guía); guías inclinadas; doble clic en una guía la gira
  con su centro movible y dos tiradores (⇧: de 15° en 15°); «Crear guías a partir de objetos» (una
  línea da una guía con su ángulo); menú de la guía con Editar guía, Borrar, Bloquear y Desbloquear
  (atenuados cuando no aplican). En Font cada glifo tiene sus guías una sola vez.
- Herramienta Mezclar (con Recortar, Cuchilla, Borrador y Silueta): mezclas vivas entre dos
  objetos con pasos, rotación y bucle, color directo u horario/antihorario, aceleraciones,
  Invertir, Separar mezcla y Quitar mezcla.
- Orientación vertical o apaisada en la ventana de creación, en las propiedades del documento y con
  dos iconos en la barra de Lienzos.
- Los objetos arrastrados a otro Lienzo pasan a ese Lienzo y se ven donde se sueltan.
- Puntas y marcadores a partir de los objetos vectoriales elegidos (Trazo, menú Objeto y menú del
  objeto; atenuado con imágenes). Editor de esquinas al estilo del de puntas: esquinas nuevas desde
  trazados del Lienzo o desde las de serie, guardadas en el documento.
- Contornear trazado y Crear contornos dan curvas Bézier en los tramos curvos (un anillo: 8 nodos
  en vez de 52, a 0,04 pt del contorno exacto).
- Casillas en lugar de interruptores en toda la app, con un solo diseño (el de Apple); en los
  títulos de sección, la casilla va delante del nombre.
- Formatos de imagen para exportar (con sus opciones) y abrir: BMP, PCX, PICT, HEIF (en macOS,
  iPadOS e iOS), ICO, ICNS, JPEG XL, WBMP, WebP, AVIF (se abre en macOS, iPadOS e iOS), TGA, TIFF
  y GIF; los lentos se escriben sin parar la ventana.
- Formatos vectoriales para exportar, con sus opciones: AI, EPS, PostScript, CDR (X3, X4, X5),
  CMX, WMF, EMF, DXF (R12, 2000, 2004) y PLT (HP-GL/2). Comprobados con dos lectores
  independientes; aún no se han abierto en los programas de diseño comerciales.
- Math lee una imagen con una fórmula o una gráfica sin inteligencia artificial externa
  (mathocr.rs y plotread.rs): fórmulas impresas de tamaño normal exactas (26 de 26, también con
  ruido), gráficas con sus funciones a menos del 2,6 %. Aún flojo: letra muy pequeña y tipos de
  letra muy distintos de los del sistema.
- La exportación SVG de rellenos de motivo ya no los deja vacíos.

## Pedidos del 12 de diciembre de 2026 (hechos el 13 de diciembre)

- La app se llama YA! Design (programa `YADesign`, «YA! Design.app», identificador
  `app.yadesign`, paquete `yadesign`); los instaladores, el flujo de GitHub y las guías llevan el
  nombre nuevo. Sigue abriendo los documentos, los ajustes y la clave de IA de cuando se llamaba
  PressCraft, y el instalador de Windows actualiza la instalación anterior. YA! Font (antes
  FontCraft) la encuentra por su nombre nuevo o el anterior, y YA! Design abre YA! Font primero.
- Sin menciones a otros programas en la interfaz, el código ni las guías (solo quedan rutas y
  nombres de formatos que el código necesita). Avisos del compilador: de 191 a 33.
- Pluma: al arrastrar, ⇧ hace el nodo simétrico, ⌥ cúspide y ⌘ (Ctrl) o ninguna tecla suavizado;
  un clic sin arrastrar hace tramos rectos. Al acercarse al primer nodo se ve la señal de cierre.
  «Unir nodos» con dos nodos superpuestos de tramos sueltos los une conservando las curvas.
  Borrar un nodo reajusta el tramo a la curva que había. La sección Nodos queda en filas que no
  desbordan la barra.
- Recortar, Cuchilla, Borrador, Silueta y Mezcla mantienen la selección con sus tiradores y
  actúan solo sobre lo elegido; la Cuchilla corta en línea recta al arrastrar; la lista del grupo
  se ve entera; la Silueta «Fuera» entra en la caja del objeto; el texto artístico admite Silueta
  y Mezcla y sigue siendo texto; siluetas y mezclas pasan a contornos con «Crear contornos»; la
  Cuchilla, el Borrador y Geometría dan curvas Bézier con pocos nodos.
- Iconos de herramientas nuevos (siluetas rellenas) y, en el Lienzo, el puntero con el icono de
  Pluma, Lápiz, Línea, Recortar, Cuchilla, Borrador y Cuentagotas.
- Marcadores de filas y columnas de las tablas más finos y sobrios.
- Ajuste por bloques (Cajas, Nodos y trazados, Otros puntos, Lienzo, Alineación y distribución,
  Líneas, Máscaras y recortes, Precisión), cada uno con su casilla.
- Guías: vuelven a su color al deseleccionarlas, se pueden nombrar (el nombre sobre la guía, en
  su color) y solo se ven dentro del Lienzo. En Font, una fuente nueva trae las guías Ascendente,
  Altura de mayúsculas, Altura de X, Línea base y Descendente con nombre, y «Exportar familia…»
  escribe los estilos como una sola familia (comprobado con el sistema).
- Math lee mejor las fórmulas: fórmulas difíciles de 19 a 29 de 30, imágenes inclinadas de 4 a
  29 de 30, letra pequeña de 16 a 22 de 26.

## Pedidos del 13 de diciembre de 2026 (hechos el 14 de diciembre)

- Linux: el error «LimitsExceeded … max_texture_dimension_3d» volvía porque el ajuste que pide a la
  tarjeta gráfica solo lo que su controlador permite se aplicaba únicamente en iPhone, iPad y
  Android; ahora se aplica en todos los sistemas (src/lib.rs `desktop_graphics`).
- Arranque más rápido: la ventana aparece un tercio antes y una muestra se abre hasta un 45 %
  antes (preparación de los glifos de la fuente del sistema corregida en vendor/epaint, barra de
  menús de macOS sin construir dos veces, perfiles de color leídos en segundo plano, Vulkan
  primero en Windows y Linux con vuelta a todo si no está). `YADESIGN_TIMING=1` mide cada etapa.
- Cuchilla: arrastrar corta en línea recta; con ⌥ (Alt) corta a mano alzada. Cuchilla, Borrador y
  Geometría conservan las curvas originales cortadas en los cruces (src/bezbool.rs): sin nodos de
  más.
- Motivos a lo largo del trazado: se curvan con el trazado y sus esquinas (src/motifbend.rs).
- Herramienta «Objetos en trazado» (al final del grupo Recortar): copias de lo elegido a lo largo
  de un trazado, vivas, con cantidad o espaciado (que se cambia al momento y arrastrando en el
  Lienzo), alineadas o rectas, desplazamiento, inicio y fin, invertir y convertir en objetos.
- Herramienta «Generador de formas» (al final del grupo Pluma): resalta las zonas de las formas
  que se solapan, une las que se pulsan o arrastran y, con ⌥, las quita.
- El texto, entero o por caracteres, admite un trazado con todas las opciones del Trazado.
- Edición de nodos: arrastrar sobre un objeto relleno elige los nodos con un recuadro; las flechas
  mueven los nodos elegidos; ⌥ y doble clic sobre varios nodos muestran tiradores para girarlos y
  escalarlos con su punto central; un tramo entre dos nodos se arrastra sin mover el objeto; los
  botones se llaman Unir, Separar y Cerrar. Las puntas y marcadores hechos con la selección
  conservan sus nodos.
- Math: con la herramienta Fórmula, la imagen elegida sigue elegida con sus tiradores, la fórmula
  o gráfica hecha queda elegida, y un clic en una fórmula la edita (en una gráfica, sus ajustes).
  Lectura de imágenes reales (capturas web, JPEG, fotos con sombra y grano, fórmulas entre texto,
  gráficas con leyendas, rejillas y curvas discontinuas) con los signos del estilo tipográfico
  clásico (assets/mathocr, licencia GUST): lecturas exactas de 44,5 % a 70,6 % en un conjunto de
  1440 imágenes; avisa con claridad cuando no puede leerla.
- Pixel: doble clic en una imagen la abre con sus capas (las herramientas crean subcapas en ella;
  Capas las muestra, oculta y bloquea); un clic fuera la cierra. Los menús solo de Pixel se
  atenúan fuera de Pixel o sin imagen elegida; «Tamaño de imagen» y «Tamaño del lienzo» actúan
  sobre la imagen elegida.

## Pedidos del 14 de diciembre de 2026 (hechos el mismo día)

- Math: comprobado lo pedido el 13 de diciembre (capturas `YADESIGN_TEST=mathpick`, `mathmade`,
  `mathclick`, `mathclickgraph`, `mathreal`).
- Propiedades de celda (herramienta Celdas): Relleno, Texto (color de la letra) y Tamaño en una
  línea, con casillas de color del tamaño de las Muestras y sin deslizador; debajo Tipografía,
  Alineación y «Como la tabla» a todo el ancho. Altura y Ancho en una línea sin deslizadores;
  «Altura óptima» y «Ancho óptimo» juntos; «Distribuir» con los botones Filas y Columnas.
- Board: añadir filas o columnas (botones, menú de la pestaña o tiradores) no cambia el tamaño de
  la caja de la tabla (`TableData::keep_box`).
- Guías: el borde de un objeto sobre una guía elige el objeto, no la guía; las guías de cada
  Lienzo se listan en la capa «Guías», al fondo de Capas (mostrar, bloquear, elegir y editar cada
  una). ⌘ (Ctrl) y clics seguidos eligen, uno tras otro, los objetos que están debajo.
- Pixel: el Cuentagotas, Recortar (máscaras de recorte), Degradado y Contorno funcionan como en
  Draw y Form con los objetos de dentro de la imagen en edición. Selección › «Crear selección»
  hace una selección de píxeles con la forma de lo elegido dentro de la imagen en edición
  (atenuada si no hay nada elegido en ella).
- Pixel: paleta Canales (src/channels.rs), en la pestaña que sigue a Capas; se abre con
  Imagen › Canales (debajo de Ajustes) o con «Canales» en el menú contextual de la imagen. Lista
  RGB, Rojo, Verde, Azul y Alfa con su miniatura; el canal elegido se ve solo, en grises, sobre la
  imagen; «Selección desde el canal», «Invertir canal» y «Duplicar como capa» (dentro de la imagen
  en edición, como una de sus capas). Captura: `YADESIGN_TEST=piccanal`.

## Pedidos del 15 de diciembre de 2026 (hechos el 15 y 16 de diciembre)

- Pixel, ajustes y filtros no destructivos (src/pixfx.rs): Imagen › Ajustes, Filtro y «Último
  filtro» sobre una imagen elegida (suelta, en edición o anidada en otra) se guardan con la imagen
  y se aplican al dibujarla (Lienzo, PNG, SVG, PDF, impresión); en Capas cuelgan de su imagen con
  Editar (lápiz o doble clic), Activar/Desactivar (ojo) y Eliminar, y menú con Subir/Bajar.
  Capturas `picfx`, `picfxedit`, `picfxdialog`, `picfxfilter`, `picfxnested`.
- Canales: casilla junto a cada canal (varios a la vez; RGB marca todos los de color); los
  ajustes y filtros se limitan a los canales marcados y se listan bajo ellos; los pinceles y las
  órdenes de píxeles solo cambian los canales marcados; canales propios (nuevo, renombrar,
  borrar, pintar en ellos), «Mezclar canales…» (a un canal o a uno nuevo) y «Duplicar canal».
  Imagen › «Convertir espacio de color…»: RGB, CMYK, L*a*b*, Escala de grises, XYZ y YCbCr, con
  profundidad, perfil, intención y compensación del punto negro; Canales muestra los canales del
  modelo (C, M, Y, K…). La profundidad de 16 y 32 bits se guarda pero los píxeles siguen en 8 bits.
  Capturas `picfxcanal`, `picfxextra`, `picfxmix`, `picfxconv`, `picfxcmyk`.
- Filtro: 63 filtros nuevos en submenús (Desenfocar, Enfocar, Ruido, Distorsionar, Estilizar,
  Artístico, Color, Mapa, Render) y «Estilos de capa» (Sombra paralela, Sombra interior,
  Resplandor exterior e interior, Bisel y relieve, Satinado, Superposición de color, de degradado
  y de motivo, Trazo) en src/filters_fx.rs, src/filters_more.rs y src/layerstyles.rs.
- Pixel: Mezclar y Objetos en trazado funcionan con objetos dentro de la imagen en edición; «Crear
  selección» usa la forma dibujada (relleno, trazo, letras; píxeles opacos de una imagen anidada);
  la pestaña Estilos no aparece mientras se edita una imagen; una imagen anidada que sobresale de
  la contenedora se elige y se transforma desde sus límites de fuera (src/picture.rs,
  src/nestedtest.rs).
- Texto artístico con Extruir: se ve en el Lienzo, en PDF y en SVG; «Crear contornos» convierte la
  extrusión en un grupo de caras vectoriales; los rellenos de degradado, malla, motivo, textura,
  puntos y procedural se conservan al deformar el texto (src/textfx.rs, src/vfx.rs). Carácter y
  Párrafo solo aparecen con texto elegido (o con la herramienta Texto sin nada elegido).
- Celdas: Relleno, Texto y el tamaño (sin la palabra) en una línea; «Alto» y «Ancho»; «Alto
  óptimo» y «Ancho óptimo»; Trazado de celda › Línea con la lista a todo el ancho y el color junto
  a Anchura (sin deslizador); Márgenes sin deslizadores (Izquierda + Derecha, Arriba + Abajo).
  Todo cabe en la barra de opciones en todos los modos (ayudas `fit_*` en src/theme.rs y la
  comprobación `YADESIGN_TEST=overflow` ampliada a las paletas fijadas).
- Barra superior: iconos Vertical y Horizontal tras «Último Lienzo» (con deshacer).
- Texto: una tabla en un marco vacío va en la primera línea; al borrar el texto de antes y de
  después de una tabla, la tabla sube y sigue fluyendo entre columnas y marcos. Editor de
  historias (Texto › Editor de historias, ⌘Y en Form; src/storyeditor.rs): estilos de párrafo a la
  izquierda, regla de profundidad, regla de texto con sangrías y tabuladores, estilos de párrafo y
  carácter, negrita/cursiva/subrayado, tamaño, ortografía, tablas y notas marcadas, texto que no
  cabe, y contador de palabras.

## Pedidos del 16 de diciembre de 2026

- Texto, párrafo, color y formas como en Draw en todos los modos (src/unify.rs, src/unifytest.rs):
  cada modo tiene, tras sus herramientas propias, Texto, Formas y figuras, Dibujo, Relleno,
  Trazado y Cuentagotas, y las paletas Color y Estilo. Los textos de los objetos de cada modo
  (piezas de un gráfico, nodos y etiquetas de un diagrama, celdas de una tabla, fórmulas) se
  editan con los mismos paneles Carácter y Párrafo de Draw; lo que su modelo no admite aparece
  atenuado. En Pixel, las herramientas y objetos vectoriales usan el relleno y trazado de Draw.
  Comprobación de anchos: 0 de 1648 pasos con algo que no cabe.
- Chart: «Vista 3D» para los gráficos con ejes, circular, anillo, embudo, rectángulos y radial
  (Isométrica, Perspectiva, Oblicua, Frontal; giro, inclinación, perspectiva, profundidad, luz,
  suelo y paredes con cuadrícula; src/chart3d.rs), tarjeta «Estilos» con 9 estilos y acabado
  (degradado, sombra, etiquetas con fondo, título, leyenda redonda; src/chartfinish.rs,
  src/chartlook.rs). Los gráficos nuevos usan el estilo «Moderno»; los guardados no cambian.
- Form: numeración y secciones, panel Lienzos con maestros y pliegos (arrastrar para ordenar y
  para aplicar un maestro), anular elementos maestros, equilibrar columnas y «Encajar marco a
  contenido» en marcos de texto, comprobación en vivo, vínculos de imágenes, «Buscar y cambiar»
  completo e «Insertar Lienzos» (src/formpages.rs, formdialogs.rs, formcheck.rs, formtext.rs).
- Board: formato de número, formato condicional, datos y resumen, importar CSV, ordenar y
  filtrar y unas 100 funciones más. Code: evento de calendario y WhatsApp, hueco para logotipo
  en el QR con comprobación, texto bajo el código y marco, «Comprobar lectura», serie de códigos.
  Graph: «Línea de tiempo» y «Diagrama de carriles», esquinas redondeadas, líneas que esquivan
  los nodos. Math: plantillas, fórmulas conocidas, numeración, copiar MathML, tabla de valores.
  Trace: preparar la imagen, ajustes guardados, vectorizar varias imágenes, fusionar parecidos.
- Deck: consola del presentador, vista general, pantalla negra, pausa, tira de vistas, PDF de
  diapositivas, avance automático y web con deslizar y notas. Font: espaciado, interletrado,
  características OpenType, letras acentuadas, importar SVG y vista previa. Pack: funda,
  etiqueta colgante, hoja de producción con varios troqueles y exportación por capas (corte,
  hendido, pegado, sangrado, registro). AI: acciones rápidas, biblioteca de indicaciones y
  estados claros sin clave o sin conexión.
- Stitch, revisado frente a los programas profesionales de bordado: satén con esquinas en
  abanico y columnas anchas partidas, refuerzos por tipo o por ancho, rellenos tatami, filas de
  satén, contornos y espiral con densidad variable, punto de cruz y festón, revisión del diseño
  con mapa de densidad, cartas de hilos con nombres, bastidores, hoja de producción en PDF,
  puntadas editables y «Quitar solapes» (src/stitchpro.rs, stitchcheck.rs, stitchlib.rs,
  stitchsheet.rs, stitchcards.rs, stitchknock.rs).

## Pedidos del 16 de diciembre de 2026, segunda tanda

Hecho (unido el 19 de diciembre):
- Chart: cada pieza (título, subtítulo, títulos y etiquetas de ejes, leyenda y cada entrada,
  etiquetas de datos, notas) con su propio Carácter completo de Draw (familia y cualquier estilo
  de la familia) y Párrafo (src/charttext.rs, src/chartplus.rs); clic en el Lienzo elige cada
  pieza. Vista 3D con control de giro en el Lienzo (arrastrar gira e inclina, con la lectura de
  los ángulos), luces Normal, Suave, Brillante, Metálico, Plástico y Mate, bisel y sombra en el
  suelo; tipos nuevos «Rayos de sol» y «Medidor»; etiquetas en llamada, superposición de barras,
  líneas de máximos y mínimos, tabla de datos y notas; galería «Estilos» arriba de las opciones
  con temas de color y la tarjeta «Acabado».
- Graph: el texto de cada nodo y de cada etiqueta de línea se compone con el motor de texto de
  Draw (src/graphtext.rs): Carácter y Párrafo completos por nodo (pendiente de unir).
- Extrusión: las caras se ven a través de los huecos de objetos combinados y de las letras
  huecas, en el Lienzo, PDF, SVG y al crear contornos (src/vfx.rs, src/pulidotest.rs).
- Board: marcadores de celdas nuevos (barras flotantes redondeadas, filas y columnas elegidas en
  el color de acento, anillo de selección con brillo suave y tiradores, pestañas «+» para
  insertar; src/tablepointer.rs).
- Lápiz y tableta con presión (src/pressure.rs y vendor/winit en macOS): grosor variable en
  Lápiz, Pincel vectorial, Línea, Pluma y Caligrafía; tamaño y opacidad en los pinceles de
  Pixel; tarjeta «Presión del lápiz» (usar la presión, mínimo, sensibilidad). Probado con
  presión simulada; falta probarlo con una tableta real.
- Editor de motivos (src/motifedit.rs, src/motifkinds.rs): Caligrafía, Difusión, Arte, Pincel
  y Mosaico (cinco casillas con vista previa de los objetos elegidos); «Crear motivo» y edición
  al elegir un motivo de la lista «Motivo a lo largo del trazado».

Hecho y unido también (19 de diciembre, tarde):
- Graph: Gantt editable (tarjeta «Tareas» con tabla de fechas, duración, avance, hitos, fases y
  dependencias; tarjeta «Calendario» con escala días/semanas/meses, línea de hoy y fines de
  semana; arrastrar barras para moverlas, sus extremos para estirarlas y los nombres para
  reordenar; src/graphganttui.rs) y «Vista 3D» de diagramas con giro (src/graph3d.rs,
  src/graph3dui.rs).
- Memoria (src/memoria.rs): historial de deshacer con tope según la memoria del equipo y pasos
  viejos que guardan solo lo que cambió (una foto de 12 Mpx con 100 pasos: de 4,6 GB a 185 MB),
  cachés con tope, pestañas de atrás que sueltan su vista, fuentes y archivos del sistema
  mapeados, menos copias en Pixel y Trace; entre un 5 % y un 30 % menos de memoria en cada modo.

Pendiente: imágenes en los gráficos.

## Pedidos del 17 de diciembre de 2026 (hechos el 19 y 20 de diciembre)

Hecho y unido (19 de diciembre, noche; prueba general 556 de 556, anchos 0 de 1672):
- Texto de Chart y Graph con las tarjetas Carácter y Párrafo de Draw (src/modetext.rs), sin
  copias en las tarjetas del gráfico o del diagrama; las piezas de un gráfico guardan también
  interlineado y sangrías. Tarjeta «Vista 3D» y control de giro comunes a Chart y Graph
  (src/view3dui.rs).
- Símbolos: «Panel Símbolos» abre la paleta; «Crear símbolo» en el menú contextual; «Editar…»
  (ventana con su propio Lienzo, Guardar y Cancelar; las copias se rehacen) y «Crear copia»
  (src/symboledit.rs); «Sin fondo» para los símbolos de las series de Chart; «Crear contornos»
  de gráficos, diagramas y envases deja un grupo de objetos editables (src/outlinemodes.rs);
  «Máxima compatibilidad» al exportar a EPS, PS, CDR, CMX, WMF, EMF, DXF, PLT y SVG
  (src/exportcompat.rs).
- Teclado: ⌘/Ctrl + «+», «=» y «−» acercan y alejan la vista centrada en lo elegido (o en el
  Lienzo), sin escalar la interfaz, en todos los sistemas; Cortar, Copiar y Pegar también como
  teclas en Windows y Linux (Ctrl+Insertar, Mayús+Insertar, Mayús+Supr); pegar lo copiado en
  otros programas: archivos, SVG, PDF, imágenes y texto con sus fuentes (src/keyclip.rs,
  src/pasteext.rs).
- Nodos: el contorno en edición se dibuja liso a cualquier zoom; doble clic en un tramo añade un
  nodo; las guías se eligen y mueven durante la edición de nodos; «Cerrar» con dos nodos
  finales de partes distintas de un trazado compuesto las une con un tramo recto; «Unir» sobre
  nodos superpuestos de tramos distintos deja uno solo con sus curvas intactas. Ajustes: cada
  opción comprobada y el aviso de qué se ajusta («Guía», «Centro», «Nodo», «Trazado · Guía»…)
  se ve con Pluma, Línea, Lápiz, formas, cotas, al mover con Selección y al arrastrar nodos
  (src/pennodes.rs, src/snapping.rs, src/canvas.rs).
- Color (src/inks.rs, src/colormgmt.rs): muestras con tintas exactas (Negro K100, Registro en
  todas las planchas, Cian C100, Magenta M100, Amarillo Y100, Rojo M100 Y100, Verde C100 Y100,
  Azul C100 M100, Naranja M50 Y100) y las nuevas con los porcentajes tecleados; el Lienzo, las
  muestras y el editor enseñan cada color CMYK exactamente como lo imprime el perfil del
  documento; PDF, EPS y separaciones escriben las tintas exactas (Registro en todas, tintas
  planas como Separation), TIFF y JPEG en CMYK por defecto en documentos CMYK; sombras,
  resplandores y contornos de efectos también con tintas exactas.

Todo hecho: prueba general 576 de 576, anchos 0 de 1672. Límites: el lápiz de presión se probó
con presión simulada (falta una tableta real); en Graph los nodos no usan símbolos, así que
«Sin fondo» está en los símbolos de las series de Chart; los bordes suavizados de un color CMYK
en el límite de la gama pueden diferir unos pocos niveles en pantalla.

## Pedidos del 22 de diciembre de 2026 (hechos el 22 y 23 de diciembre)

Hecho y unido:
- Motivo a lo largo del trazado: con líneas elegidas, el Editor de motivos cambia solo la copia
  propia de esas líneas; sin nada elegido, cambia el motivo del documento (no el de la app ni el
  de otros documentos); «Copiar motivo» junto a «Crear motivo…» (src/motifedit.rs,
  src/motifkinds.rs).
- Texto: sin la tarjeta Trazado ni la fila Color de Carácter al elegir un texto (el color del
  texto va por Relleno); «Resaltado» con su propio color. Graph: un nodo puede mostrar un símbolo
  (del documento o un icono) y «Sin fondo» deja solo el símbolo. Armonías: ya no hay paleta
  aparte; «Rueda de colores…» y el menú abren la paleta Color con sus armonías. Paleta Color: el
  campo que se cambia (Relleno o Trazado) aparece delante con su color actual, sin la leyenda.
  Las ventanas de diálogo se pueden arrastrar por su parte de arriba (src/movewin.rs).
- macOS: el Info.plist declara «Documento de YA! Design» (.presscraft, tipo app.yadesign.document,
  con icono de documento) y PDF, SVG, EPS, AI e imágenes como alternativas de «Abrir con»; la app
  recibe los archivos del Finder, del Dock y de `open` (vendor/winit: application:openURLs: y
  application:openFiles:) y los abre en pestañas (src/macopen.rs). Comprobado en este Mac: el
  Finder dice «Documento de YA! Design» y un doble clic abre el documento en la app abierta.

- Selección (src/selbox.rs): ⇧⌥ en un tirador escala desde el centro y en proporción; la caja de
  la selección (y An/Al) va por el borde exterior del trazado tal como se dibuja (dentro, centrado
  o fuera, esquinas en inglete, redondas o biseladas, extremos y puntas de flecha); los objetos
  dejados fuera de los Lienzos se eligen con un clic o un recuadro y se mueven, escalan, giran e
  inclinan; «Bloquear aspecto» (candado entre An y Al); Distribuir por bordes izquierdos, derechos,
  superiores e inferiores y espacio igual en horizontal y en vertical; la caja del texto artístico
  va de la letra más alta al trazo más bajo; el texto artístico se pega a las guías por los bordes
  de su caja y por su línea base (si ambos quedan casi en el mismo sitio, gana la línea base), y
  las guías arrastradas se pegan a esos bordes y a la línea base.
- Edición de nodos (src/pennodes.rs, src/charnodes.rs): ⇧ al arrastrar nodos va en pasos de 5°;
  doble clic en el trazado para entrar y doble clic fuera para salir; un recuadro empezado fuera
  elige solo nodos; Cúspide, Suavizado, Simétrico, Añadir nodo, Borrar nodo, A línea, A curva y
  Separar actúan en todos los nodos elegidos (Unir sigue siendo para dos). El texto artístico
  muestra un nodo bajo cada carácter: se eligen, se mueven y, con doble clic en uno, aparece la
  caja de ese carácter para escalarlo, girarlo e inclinarlo solo a él. La extrusión sale del borde
  exterior del trazado (de dos líneas también; sin trazado, del contorno), en el Lienzo, en
  «Crear contornos», en PDF y en SVG.

Todo hecho: prueba general 624 de 624, anchos 0 de 1672.

## Pedidos del 23 de diciembre de 2026 (hechos el mismo día)

- Graph y Chart: el texto de los nodos, de las etiquetas de las líneas y de los títulos,
  subtítulos, títulos de los ejes y notas de los gráficos se escribe en el propio Lienzo con un
  cursor: un barrido con el puntero (o ⇧ con las flechas) elige letras, el doble clic una palabra
  y ⌘A todo; Carácter y Párrafo actúan solo sobre lo elegido (por ejemplo, el nombre en una
  tipografía y el cargo en otra). Lo que se escribe toma el formato de la letra anterior; ↩
  termina, ⇧↩ empieza otra línea, Esc lo deja como estaba. Los formatos por partes se guardan con
  el texto (src/richruns.rs, src/richedit.rs); se componen con el mismo motor que dibuja el texto,
  así que el cursor y lo elegido caen sobre las letras tal como se ven.
  En Chart, el doble clic en un título lo abre para escribir (en el resto del gráfico sigue
  abriendo la tabla de datos). Límite: en los nodos de ER y UML, cuyas líneas se ordenan solas,
  se sigue escribiendo en el campo de siempre, sin formatos por partes.
- Listas desplegables con un chevrón (src/presetfield.rs): la familia de la fuente abre la lista
  de todas las fuentes; el subtipo tiene un solo chevrón con los estilos de esa familia; Tamaño,
  Interletraje, Espaciado (interletreado), Interlineado (con «Auto» y porcentajes) y Línea base
  abren sus valores más usados, en la unidad de texto del documento.

Todo hecho: prueba general 630 de 630, anchos 0 de 1672.

## Pedidos del 24 de diciembre de 2026 (hechos el mismo día)

- Listas con chevrón: el chevrón de Familia, Tamaño, Interletraje, Espaciado, Interlineado y
  Línea base va dentro de la misma caja que su campo, como el del subtipo; todas las listas de la
  aplicación usan el mismo chevrón. La lista de fuentes vuelve a abrirse después de elegir una.
- Interletraje: lista con Métrico (el de la fuente), Óptico (calculado con la forma de las
  letras, src/optkern.rs) y Ninguno, en Carácter y en los estilos de carácter.
- Deck: solo Selección (la herramienta de partida, que muestra el Lienzo entero), Vistas, Mano y
  Zoom. Vistas muestra la vista elegida: se arrastra dentro de ella la vista o la capa elegida y
  se acerca con pellizco o ⌘ y la rueda. «Capas» lista las capas del documento con su visibilidad
  (ojo) y su acercamiento propio en cada vista. «Nueva vista» y «Borrar vista» en la misma línea;
  sin «Transición por omisión» ni X, Y, Ancho y Giro. Transiciones nuevas: Giro 360°, Rebote,
  Temblor, Desleído de tinta, Trama de semitonos, Barrido, Círculo, Persianas, Empujar, Cubrir,
  Acercar y Píxeles. El PDF usa las transiciones estándar del formato y se abre a pantalla
  completa; la web son dos páginas enlazadas: «Control» (vista actual, anterior y siguiente,
  notas, reloj, pantalla completa) y la presentación en otra ventana. Límite: la web toma el
  Lienzo de la primera vista.
- Texto: con un texto elegido, la herramienta Texto ya no muestra la sección Trazado (está en la
  herramienta Trazado). Al redimensionar un texto artístico en el Lienzo, su escala pasa a su
  tamaño de letra, así que Tamaño muestra el tamaño real (estirado, también su escala horizontal).
  Los nodos por carácter (Selección · nodos) eligen cada letra; el doble clic en su nodo muestra
  su caja para escalarla, girarla o inclinarla sola.
- Rellenos del texto (herramienta Relleno): «Relleno texto 1» es el color de las letras y
  «Relleno texto 2…» los rellenos añadidos sobre ellas; «Fondo marco 1» es el fondo de la caja y
  «Fondo marco 2…» los fondos añadidos encima. «+ Añadir relleno» es una lista con «Relleno de
  texto» y «Fondo de marco»; los fondos se suben, bajan y quitan, y salen en PDF.
- Degradados: el clic en un paso abre la paleta Color de siempre con el color del paso (sin
  tarjetas ni paletas aparte); su posición y Quitar siguen en la lista de colores de Relleno.
- «Ningún color» en la paleta Color para cualquier relleno de un texto (sus letras, los rellenos
  sobre ellas y los fondos de la caja).
- Chart: la leyenda puede ir arriba o abajo en un extremo (izquierda o derecha) o dentro del área
  de datos en una de sus esquinas, sobre un recuadro propio, y se desplaza con X e Y (o
  arrastrándola) con un botón para volver a su sitio.

Todo hecho: prueba general 636 de 636, anchos 0 de 1589.

## Pedidos del 24 de diciembre de 2026, segunda tanda (hechos el mismo día)

- Un texto artístico con Silueta la conserva al deformarlo (Arco…): sus pasos rodean las letras
  deformadas, en el Lienzo, en PDF, en SVG y en «Crear contornos».
- «Crear contornos» de un objeto deformado (o de un texto) da un trazado con la forma que tenía
  deformada, calculada con precisión y ajustada con curvas suaves, sin deformación aparte.
- Capas: «Hacia delante» y «Hacia atrás» pasan el objeto a la capa de arriba o de abajo cuando
  llega al borde de la suya; una fila se arrastra a otra capa (dentro) o junto a otro objeto
  (delante o detrás); tras hacer clic en una fila, ↑ y ↓ hacen lo mismo con el teclado.
- Deck: con Mano el Lienzo se desplaza dentro de la vista elegida (Zoom lo acerca a través de
  ella). «Presentar» abre la presentación en otra ventana y deja aquí los Controles.
- Deck: al componer cada vista, una capa ya no tapa el papel ni las capas de abajo (se veían
  cuadritos de transparencia): el PDF y la presentación muestran la vista entera, con su fondo.
  El PDF se abre a pantalla completa, de página en página, con el título del documento.
- «Relleno texto 1» admite cualquier tipo de relleno (degradados, patrones, texturas…) con su
  Opacidad y Fusión; «Fondo marco 1» dibuja su Opacidad y Fusión (también en PDF y SVG); todos los
  campos de color de los rellenos de un texto admiten «Ningún color».
- Chart: leyenda «Arriba centrada» y «Abajo centrada»; título arriba, abajo, a la izquierda o a
  la derecha (estas dos en vertical); «Vista 3D» se activa en «Estilo» (sus ajustes aparecen
  mientras está activa); marcas de la leyenda: cuadrados, círculos, triángulos, rombos,
  estrellas, hexágonos o barras, con su tamaño en % del texto de la leyenda.

## Pedidos del 24 de diciembre de 2026, tercera tanda (hechos el mismo día)

- Deck: campos numéricos en lugar de deslizadores (Proporción personalizada, Avanzar sola cada,
  Tiempo previsto, Duración, Alejamiento, Avanzar sola a los). «Vistas» y «Vista elegida» son
  una sola sección.
- Deck, «Capas»: una lista «Efecto» para la capa elegida con 21 efectos de visualización
  (aparecer, entrar por cada lado, acercarse, alejarse, girar, remolino, rebotar, elástico,
  latido, temblor, balanceo, voltear, barrido, cortina, desplegar, caer, elevarse). Aparte de la
  transición: la capa no se ve durante ella y entra después, una capa tras otra; igual en la
  página web.
- Deck: al Presentar se ven todos los objetos de la vista, y los colores de las vistas son los
  del Lienzo (su perfil, CMYK como se imprime, HDR con su exposición), en la presentación, las
  miniaturas y la página web.
- Controles (en YA! Design y en la página web): arriba el nombre de la presentación (más grande),
  el reloj, Reiniciar reloj, Anterior, Siguiente, Abrir presentación y Pantalla completa; la vista
  activa en ¾ del ancho; en el ¼ restante, la vista anterior, la siguiente debajo y las notas en
  todo el alto que queda (con barra de desplazamiento). Los Controles se ponen a pantalla completa
  (en el navegador al abrirse, o al primer clic si el navegador lo exige). Cerrar la ventana de la
  presentación no la termina: «Abrir presentación» la vuelve a abrir.
- Selección: «Efectos» lleva «Extruir» debajo, con campos numéricos (Profundidad, Dirección,
  Tamaño del fondo, Desde, Intensidad, Sombreado de las caras, Ancho del bisel), igual que «Radio
  de las esquinas»; «Con relación a» es una lista (Lienzo, Objetos, Primer elegido, Último
  elegido); «La selección» solo con sus dos iconos.
- Límites: la página web usa el Lienzo de la primera vista; las imágenes de la web llevan sus
  propios píxeles.

## Pedidos del 26 de diciembre de 2026 (hechos el mismo día)

- «Crear contornos» de un objeto deformado (Arco, Arco inferior…): cada tramo se sigue tal como lo
  dobla la deformación y se vuelve a trazar con curvas Bézier ajustadas a una centésima de punto
  aproximadamente, sin tramos de rectas cortas; los nodos quedan donde estaban, con pocos más, y lo
  que la deformación deja recto (una perspectiva, los lados de un arco) sigue siendo una recta.
- Deck: la Mano mueve la capa elegida en «Capas» a través de la vista («Toda la vista»: todo el
  Lienzo); «Capas» se muestra también con la Mano. Bajo «Efecto», «Duración» con su campo numérico
  (también en la presentación y en la página web).
- «Relleno texto 2» en adelante: cualquier tipo de relleno, Opacidad, Fusión y «Ningún color» en
  sus campos de color. «Fondo marco 2» en adelante: igual, y su opacidad y fusión van con él al
  subirlo, bajarlo o quitarlo (también en PDF y SVG).
- Campos numéricos de todos los modos: un fondo que resalta sobre su sección, ▲ ▼ siempre a la
  derecha (⇧: pasos de 10, ⌥: de una décima), se arrastran a izquierda y derecha, y aceptan las
  unidades escritas tras el número (5pc, 6pt, 5mm, 5cm, 1in, 1p6…); también el valor de los
  deslizadores.
- El candado de «Bloquear aspecto» es un botón grande y centrado entre «An» y «Al»: azul con el
  candado cerrado en blanco cuando está activo.
- Redimensionar una caja de texto de párrafo con ⇧⌘ (⇧ Ctrl en Windows y Linux): crecen con ella
  las letras, sangrías, espacios, márgenes interiores y medianil, y las tablas, gráficos e imágenes
  anclados en su texto; soltar las teclas durante el arrastre deja el texto como estaba.
- «Anclar a texto» (menú Texto de Draw, Form y Pixel, y menú contextual, tras «Ajuste de texto»):
  - «Anclar con el párrafo»: cursor de texto, el párrafo bajo el puntero se ilumina y al hacer clic
    el objeto queda antes del párrafo (si estaba por encima de su mitad) o después, en un párrafo
    propio que fluye con el texto a otras columnas y cajas enlazadas;
  - «Anclar como carácter»: el objeto ocupa su ancho en la línea, se apoya en la línea base y se
    desplaza con el texto (la línea crece para que quepa);
  - «Anclar a caja de texto»: flecha de selección roja y la caja bajo el puntero iluminada; el
    objeto sigue a la caja (también a otro Lienzo) conservando su posición, y se puede mover por su
    cuenta;
  - «Desanclar de texto»; Esc cancela la elección. El objeto conserva todas sus propiedades.
- «Ajuste de texto»: Cuadro delimitador, Forma del objeto, Saltar objeto, Saltar a la columna
  siguiente y Contorno personalizado; lados (ambos, izquierdo, derecho, el más ancho): con «Ambos
  lados» el texto sigue a la derecha del objeto en la misma línea; distancia (una o una por lado);
  el contorno se edita en el Lienzo como un trazado: se arrastran sus nodos, un clic en su línea
  añade uno y ⌥ clic lo quita. Con un objeto elegido se ve su contorno de ajuste. «Opciones de
  ajuste…» abre la paleta también en Draw y Pixel.
- Página web de Deck: en «Control» la vista actual, la anterior y la siguiente conservan la
  proporción de la presentación al tamaño que quepa.
- Compilaciones en GitHub: YA! Design se compila en 16 partes en paralelo (con LTO fino) y las dos
  bibliotecas propias (vendor/) y egui salen de la caché en lugar de compilarse en cada envío
  (packaging/vendor-outside.sh); la caché se guarda aunque falle un paso posterior.

## Pedidos del 26 de diciembre de 2026, segunda tanda (hechos el mismo día)

- «Crear contornos» de un objeto deformado: cada tramo se ajusta con el menor número de curvas
  Bézier que lo siguen a una centésima de punto (antes se partía en mitades), así quedan menos
  nodos; comprobado con las 15 deformaciones en rectángulos, elipses y texto («Arco inferior»…).
- Página web de Deck, «Control»: la barra de arriba pasa bajo la vista actual en dos filas: el
  nombre de la vista, el reloj, «Pausar» (detiene el reloj y el avance automático; «Continuar» lo
  sigue) y «Reiniciar reloj»; debajo «Anterior», «Siguiente», «Abrir presentación» (en una línea,
  con el botón más ancho), «Pantalla completa» y «Terminar» (cierra la presentación y para el
  reloj).
- Deck: al elegir una transición para una vista, o un efecto para una capa de «Capas», la vista
  lo reproduce (la transición desde la vista anterior y luego las capas con sus efectos);
  cualquier clic en ella lo detiene.
- Deck: efectos de capa «Fundido» y «Fundido a negro» (justo tras «Aparecer»), también en la
  presentación y en la página web.
- Las guías se ajustan (snapping) a lo mismo que el Lienzo (bordes, nodos, cuadrícula…) y muestran
  dónde se ajustaron.
- Ajustes: en «Avanzado» › «Nodos y trazados», «Nodos de cúspide», «Nodos suavizados» y «Nodos
  simétricos» en lugar de «Nodos de esquina» y «Nodos suaves»; guías y objetos se ajustan a cada
  tipo de nodo marcado.
- Un objeto, gráfico o imagen anclado con su párrafo se elige como texto con la herramienta Texto
  (se resalta entero) y recibe las opciones de párrafo: alineación, espacio antes y después…
- Un objeto anclado a una caja de texto con ajuste de texto lo conserva al llevar la caja a otro
  Lienzo (antes había que volver a elegirlo).
- Herramienta Texto: sigue elegida al escribir en texto artístico o de párrafo (también tras un
  doble clic); un clic en un texto lo edita y un clic fuera termina la edición.
- Code: la vista previa cambia al elegir otro tipo de código; su barra de herramientas solo tiene
  Selección, Código y Mano (con Zoom dentro).
- Pixel, «Pinceles»: diez pinceles nuevos que siguen la presión del lápiz (Pluma de tinta, Pincel
  de tinta, Acuarela, Óleo, Carboncillo, Pastel, Grafito, Crayón, Pincel seco y Aerosol), con grano
  de papel y dispersión; sus campos (Tamaño, Dureza, Opacidad, Flujo, Espaciado) y los de «Presión
  del lápiz» (Mínimo, Sensibilidad) son campos numéricos sin deslizador.
- Pixel, opciones de Pincel, Lápiz de píxeles, Borrador, Tampón de clonar, Pincel corrector,
  Desenfocar, Dedo, Enfocar, Sobreexponer, Subexponer, Esponja y Solarizar: Tamaño y Dureza en una
  línea, Opacidad y Flujo en la siguiente, sin los campos de color (tampoco en Bote de pintura).
- Pixel, herramientas anidadas: Bote de pintura con Pincel, Lápiz de píxeles y Borrador; Lazo,
  Lazo poligonal y Varita mágica con los marcos rectangular y elíptico; Sobreexponer, Subexponer,
  Esponja y Solarizar con Desenfocar, Dedo y Enfocar.

## Pedidos del 27 de diciembre de 2026 (hechos el mismo día)

- Deck, «Presentar»: los Controles tienen la disposición de la página Control del archivo HTML
  (la vista activa en ¾ del ancho y debajo su nombre, dónde está, el reloj con la hora, «Pausar» y
  «Reiniciar reloj», y luego «Anterior», «Siguiente», «Abrir presentación», «Pantalla completa» y
  «Terminar»; a la derecha la vista anterior, la siguiente y las notas). «Pausar» detiene el reloj
  y el avance automático. La presentación se abre en una ventana nueva, al frente: los Controles ya
  no pasan solos a pantalla completa (en macOS eso dejaba la ventana nueva en otro escritorio).
- «Crear contornos» de una Silueta: sus pasos salen del contorno exacto (también deformado) y son
  curvas Bézier, no tramos rectos que imitan una curva.
- Ajustes: las guías también se ajustan donde tocan un trazado y donde se cruzan dos; al moverlas
  (o sacarlas de la regla) se ve la línea, el punto con el que se alinean y qué es («Borde»,
  «Esquina», «Nodo de cúspide», «Intersección», «Trazado»…).
- Mover nodos con ⇧: solo a 0°, 45° o 90°.
- Pixel, «Recortar» con una capa de píxeles elegida: recorta esa capa metiéndola en una Máscara de
  recorte, en su sitio; el Lienzo se recorta solo sin capa elegida.
- Con ⌘ (Ctrl), el objeto elegido dentro de una máscara de recorte se arrastra dentro de ella; un
  ⌘-clic sin mover sigue eligiendo el objeto de debajo.
- Texto en varias columnas: al elegir texto en una columna solo se elige el de esa columna; pasando
  el puntero a otra columna se extiende a ella.
- Paleta Color: con un grupo (o varios objetos) de un mismo color elegido muestra ese color.
- Cuentagotas: toma el color propio del objeto (su relleno, su trazo o el de la letra) exacto, no
  el del píxel dibujado.
- Selección nodos: «Radio» solo con su campo numérico, sin deslizador.
- Herramienta Texto: sin la sección «Trazado» (el trazo de las letras está en la herramienta
  Trazado); Carácter y Párrafo siempre a la vista.
- Pixel: Desenfocar, Dedo, Enfocar, Sobreexponer, Subexponer, Esponja y Solarizar anidadas con
  Tampón de clonar y Pincel corrector.

## Pedidos del 27 de diciembre de 2026, segunda tanda (hechos el mismo día)

- Opciones de herramienta (todas las herramientas y secciones): solo campos numéricos, sin
  deslizadores; cada campo va alineado a la derecha, con su nombre a la izquierda.
- Donde un campo tiene el chevron de su lista desplegable ya no lleva también las flechas ▲▼ para
  subir o bajar el valor.
- Tipos de relleno (Patrón, Textura, Puntos y Procedural, y los mosaicos de tipo): al abrir las
  listas, cada opción se ve con su vista previa, dibujada igual que en el Lienzo.
- Pixel, sección Pinceles: los pinceles van en una lista desplegable, cada uno con un trazo de
  muestra; debajo, una vista previa del pincel elegido según Tamaño, Dureza, Opacidad, Flujo y
  Espaciado, y la opción «Prueba», un recuadro blanco para probar el pincel (con el color y el modo
  de la herramienta) con el botón «Limpiar» debajo.
- macOS, perfiles ICC: se listan también los perfiles sin extensión de ColorSync (como los de
  algunas impresoras) y los que instalan los controladores de impresora en /Library/Printers. La
  ventana se dibuja en sRGB, así los colores se ven iguales en todos los monitores y modos.

## Pedidos del 27 de diciembre de 2026, tercera tanda (hechos el mismo día)

- Todas las cajas de las filas de opciones (números, listas, un campo con el chevron de su lista,
  pozos de color) tienen el mismo ancho y alto y el mismo borde que las listas de la fuente, y van
  alineadas a la derecha; el número y su chevron forman una sola caja. El estilo de la fuente se
  alinea con las demás cajas. El panel de opciones es algo más ancho para que quepan dos cajas por
  fila; en una paleta fijada en ese panel las filas de dos cajas se estrechan lo justo.
- Los números se muestran sin decimales de más en toda la aplicación (100 %, no 100.0 %); al
  escribir se siguen aceptando decimales y se muestran los que tenga el valor.
- Carácter: Normal, Todo en mayúsculas, Versalitas y Todo en versalitas se ven como «Aa», «AA», una
  A con una versalita y dos versalitas, cada uno con su ayuda.
- Párrafo: los mismos cambios y sin la casilla «auto» del interlineado («Auto» está en su lista).
  Las viñetas van en una cápsula del ancho de la tarjeta (antes se salían); el separador de los
  números tiene su propia fila.
- Chart y Graph: la herramienta Gráfico o Diagrama sigue elegida mientras se trabaja dentro del
  gráfico o diagrama (también recién creado); un clic fuera pasa a Selección.
- Chart: la tarjeta «Estilos» se quitó; sus estilos (con vista previa) van al principio de «Estilo»,
  con una sola fila de colores. El orden sigue al de Graph: Gráfico, Estilo, Carácter, Párrafo,
  Vista 3D, la parte elegida, lo propio de cada gráfico y Organizar.
- «Vista 3D» se activa con la casilla de su propio título, en Chart igual que en Graph (ya no está en
  «Estilo»).
- macOS, perfiles ICC: también se listan los perfiles que traen dentro las aplicaciones instaladas
  (por ejemplo FOGRA39, SWOP o Japan Color), como los ve otra aplicación de diseño instalada.

## Pedidos del 27 de diciembre de 2026, cuarta tanda (hechos el mismo día)

- Chart: nueve estilos nuevos (Elegante, Nórdico, Editorial, Medianoche, Joyas, Mediterráneo,
  Aurora, Rosa y Fresco; dieciocho en total). «Colores» se llama «Temas», como en Graph, y hay
  veinte temas armónicos, los mismos en Chart y en Graph (src/themes.rs).
- «Vista 3D» (Chart y Graph): sin casilla en el título; al desplegarla, la casilla «Habilitar» da
  acceso a sus opciones (atenuadas mientras está desmarcada).
- «Posición y tamaño»: el candado sin recuadro, azul (el de los botones de modo) al bloquear; el
  punto de referencia es el mismo selector que el anclaje del contenido en la configuración del
  documento, sin recuadro. En los modos de color, «GRIS» en mayúsculas.
- Efectos: «Opacidad» a la derecha; Uniforme, Lineal y Radial ocupan el ancho de la tarjeta; en
  Sombra, «Desenfocar» completo con su caja a la derecha, y X, Y y la opacidad debajo de esos tres
  botones.
- Párrafo: las nueve alineaciones con sus iconos (izquierda, centro, derecha, justificar con la
  última línea a la izquierda, centrada o a la derecha, justificar todas, hacia el lomo y lejos del
  lomo). Filetes, sombreado y borde: estilo de línea (continua, punteada, discontinua, doble…),
  esquinas redondeadas, ancho del texto o de la columna y unir con los párrafos vecinos.
- Trazado: iconos de guion y hueco en «Editar los guiones»; Esquinas, Extremos y Posición como
  iconos del mismo tamaño, a la derecha. «Guardar línea como pincel». Vista previa de «Varias
  líneas» más alta.
- Duplicación avanzada y Cotas: todas las cajas a la derecha; Cotas con iconos para Encima, En la
  línea y Debajo. Los pozos de color miden lo mismo que las muestras de la paleta Color.
- Selección – nodos: «Crear contornos / Editar nodos». «Crear contornos» convierte el motivo a lo
  largo del trazado en objetos editables.
- Exportar a AI, CDR, CMX, SVG y los demás formatos vectoriales: todo salvo el texto de párrafo
  sale en contornos, para que otras aplicaciones lo lean igual.
- Stitch: el hilo con sus cabos y la torsión marcada en claro y oscuro, más realista.
- Iconos nuevos (los dibujos de la persona): el de la app sobre la placa redondeada de macOS con su
  sombra, como el de YA! Font, igual en todos los sistemas; el de los documentos; y el logotipo
  debajo del icono en «Acerca de». Las versiones se numeran desde Alfa 1.0.0 (compilación 1), y
  después Beta, Release Candidate y la versión final (brand.rs: STAGE y BUILD).

## Pedidos del 28 de diciembre de 2026 (hechos el mismo día)

- Chart, Estilo: «Fondo del área» tiene, tras su color, el botón «Imagen» para poner una imagen
  detrás de los datos (con Rellenar, Estirar o Mosaico, y Quitar).
- Chart, «Datos del gráfico»: «Datos CSV», tras «Pegar tabla», toma los datos de un archivo CSV
  (comas, punto y coma o tabuladores; UTF-8 o Latin-1); «Orden ascendente» y «Orden descendente»
  ordenan los datos según la serie elegida (o la primera), cada categoría con todo lo suyo.

## Pedidos del 28 de diciembre de 2026, segunda tanda (hechos el mismo día)

- «Crear contornos» en dos pasos: una forma o figura dinámica pasa a trazado conservando su línea
  tal cual (motivo a lo largo del trazado, varias líneas, pinceles…); aplicado otra vez a un
  trazado, cada parte de su línea pasa a contorno relleno (las piezas del motivo, cada una de las
  varias líneas en su color, el área del pincel, las puntas), con su relleno aparte (ops.rs:
  `line_parts_outlined`). En los archivos para otros programas, solo las líneas que no saben
  dibujar.
- Selección - nodos: el botón dice «Crear contornos y Editar nodos».
- Chart: la imagen de «Fondo del área» se ve también en 3D (en la pared del fondo, o detrás de la
  escena); «Imagen» es un icono (azul con imagen puesta) y «Quitar», el bote de basura.
- El candado de la relación de aspecto (Selección) es sólido.
- Barras de herramientas: Graph (Selección, Diagrama, Enlace, Mano/Zoom), Chart (Selección,
  Gráfico, Mano/Zoom), Math (Selección, Fórmula, Mano/Zoom), Pack (Selección, Envase, Mano/Zoom) y
  Trace (Selección, Vectorizar imagen, Mano/Zoom); cada modo empieza con su herramienta propia.
- Stitch: al convertir en bordado, el orden de puntadas se optimiza: los objetos del mismo hilo
  seguidos, cada contorno cerrado empezado donde está la aguja, las piezas de un objeto de la más
  cercana a la más lejana; el aviso dice cuántos saltos se ahorran.
- Iconos de la aplicación y de los documentos (.presscraft) en todos los sistemas: Windows (icono
  dentro de YADesign.exe desde assets/yadesign.ico, asociación del tipo con su icono y «Abrir
  con»), Linux (tipo MIME e iconos de documento), iPhone/iPad (tipo de documento con su icono) y
  Android (icono del lanzador en mobile/res); macOS ya los tenía.
- Juego de iconos nuevo (carpeta «YA! Iconos» del escritorio): la plumilla con la flor sobre la
  baldosa de YA! Font, el documento con «PDF» y el logotipo nuevo en «Acerca de» (montados por
  app/target/iconos-ya/make.py, sin los tiradores de edición). Tamaños de todas las vistas de
  archivo: Windows 16 a 256 (15 tamaños, también para pantallas al 125–400 %), Linux 16 a 512 y
  escalables, macOS 16 a 1024, iPhone/iPad todos los del sistema (inicio, Spotlight, Ajustes).
  Tema oscuro: icono por capas (assets/YADesign.icon) del que macOS 26 y iOS 26 sacan sus versiones
  oscura, tintada y transparente; icono oscuro propio para iOS 18 y la ventana de Windows y Linux
  cuando el sistema está oscuro; icono adaptable de Android con capa monocroma (iconos temáticos);
  «Acerca de» y la ventana de inicio usan el oscuro en el tema oscuro. El iPad ya no tiene esquinas
  negras en su icono. Windows y Linux no cambian los iconos de los archivos según el tema.
- 29 de diciembre: los iconos siguen la especificación del icono de YA! Font (su appicon.rs): placa
  clara #F6F6F8→#E4E4E8 con borde fino, brillo de cristal en el borde, sombra de diez capas 12
  puntos abajo y el dibujo a dos tercios de la placa; placa oscura #2C2C2E→#1C1C1E con el violeta
  del dibujo aclarado; app y documentos en claro y en oscuro (PNG, .ico, .icns, .svg), Android con
  sus iconos de noche, y el icono del Dock y de la ventana sigue al tema del sistema mientras la app
  corre. La copia instalada en /Applications era la 0.2.0 del 27 de diciembre, con el icono morado
  original: por eso no se veían los iconos nuevos; se reemplaza por la nueva
  (packaging/macos/build-dmg.sh --this-mac compila solo la de este Mac).
- Guías: se ajustan a los cruces de otras guías al moverlas, girarlas, mover su punto central o
  sacarlas de la regla, y lo señalan en el Lienzo («Intersección · Guía»).
- Colocar acepta todo lo que YA! Design abre (menos fuentes): sus propios documentos (PDF y
  .presscraft), otros PDF y dibujos de otros programas, como un grupo editable de su primer Lienzo.
- Tab: además de ocultar la interfaz, muestra el Lienzo activo como se imprime, sin guías,
  cuadrícula, márgenes, bordes de marcos ni lo que queda fuera de él.

## Pedidos del 29 de diciembre de 2026 (hechos el 29 y 30 de diciembre)

- Versión 1.0 en Alfa: «Versión 1.0 (Build A20261229-1)» en Acerca de (cuadrado, como en YA! Font
  y YA! Box) y en todos los instaladores (BUILD.txt, packaging/next-build.sh y version.sh).
  packaging/macos/install-app.sh compila, reemplaza la app en Aplicaciones y la registra.
- Iconos de la carpeta del escritorio (app, documento, librería y logo) con el contenedor de
  YA! Font y los colores de YA! Box, claros y oscuros, en todos los sistemas.
- Alinear y distribuir: objetos en las opciones de Selección, nodos en las de Selección - nodos, y
  el panel (antes «Alinear») con los dos.
- Librerías (.ydl): documentos de YA! Design con motivos, símbolos, patrones, esquinas, formas y
  puntas; iconos Crear librería y Abrir librería en cada sitio; abrir un .ydl añade lo que trae.
- Motivos: Crear, Copiar, Borrar (solo los del documento o de una librería) como iconos; colores
  del motivo en filas de 7. Símbolos y Puntas: sus botones como iconos.
- Formas personalizadas: «Añadir a las formas…» (menú Objeto y menú del objeto) pide un nombre y
  la pone al final de las formas; Guardar forma y Borrar sobre «Básicas»; sin «Mis formas».
- «Crear punta con la selección»; el menú del objeto sigue el orden de Edición, Objeto y Texto;
  «Copiar propiedades de…» con el puntero rojo de Selección; «Simplificar trazado».
- Caja de selección en los límites reales (puntas de la estrella, copias de un motivo disperso,
  envolventes); Crear contornos de motivos con curvas y pocos nodos; la Silueta crece con el
  objeto; las esquinas de Mosaico encajan con los laterales a cualquier ángulo.
- Colocar un PDF de varias páginas: ventana para elegir las páginas y dónde ponerlas.
- Font: la sección Glifos como el panel Glifos. Capas: Intro guarda el nombre y Esc lo deja.
  Pixel: los pinceles, el lápiz, el borrador y el bote pintan en la capa nueva elegida.
- Cuarto oscuro (Imagen › Cuarto oscuro, pestaña tras Capas en Pixel): revelado no destructivo de
  RAW y TIFF en coma flotante de 32 bits con pila de módulos (Exposición, Balance de blancos,
  Color, Curvas, Nitidez, Perspectiva, Reducción de ruido), perfil de salida, prueba de impresión,
  importación desde cámaras y tarjetas (DCIM) y carpeta vigilada que trae las fotos nuevas solas.
- GitHub: los trabajos de Mac e iOS piden macOS 15 (con macos-latest esperaban un Mac y GitHub
  los cancelaba a los 15 minutos); la app universal se compila de una vez para los dos
  procesadores.

## Plataformas

- macOS (Apple Silicon e Intel), Windows (x64 y ARM64) y Linux (amd64 y arm64): compilan en
  cada envío y salen como un instalador universal por sistema (.dmg, instalador .exe y .deb) que
  instala la versión del procesador del equipo. Cada instalador se prueba instalándolo.
- Pendiente en escritorio: firmar los instaladores (Developer ID y notarización de Apple, firma de
  código de Windows) para que se abran sin avisos la primera vez.
- Android (x64 y ARM64) e iPhone/iPad: compilan y se abren. Probado en el emulador de Android
  (Android 17) y en el simulador de iPad. Ocupan la pantalla completa y la interfaz se escala para
  caber en pantallas pequeñas.
- iPhone y iPad (10 de diciembre de 2026): GitHub crea en cada envío
  `YA-Design-<versión>-iOS.ipa` (packaging/ipados/build-ipa.sh, como el de YA! Font) con firma
  local, pantalla completa, icono propio a sangre y su carpeta Documentos visible en Archivos; lo
  revisa packaging/ipados/check-ipa.sh y «Publicar la versión» lo incluye.
- Pendiente en móviles:
  - botones y tiradores más grandes para los dedos;
  - selectores de archivos y portapapeles del sistema;
  - firmar el .ipa con una cuenta de desarrollador de Apple para la App Store.
