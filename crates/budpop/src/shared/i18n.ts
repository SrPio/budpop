import { api } from "./api";
import type { BatterySource, Language } from "./types";

const en = {
  battery: {
    single: "Battery",
    left: "Left",
    leftShort: "L",
    right: "Right",
    rightShort: "R",
    case: "Case",
    charging: "Charging",
    empty: "Empty",
    low: "Low",
    medium: "Medium",
    full: "Full",
  },
  sources: {
    none: "Waiting for battery data",
    apple: "Apple proximity broadcast",
    fast_pair: "Google Fast Pair broadcast",
    xiaomi: "Xiaomi broadcast",
    controller: "Reported by the controller",
    windows: "Reported by Windows",
  } as Record<BatterySource, string>,
  popup: {
    lowBattery: "Low battery",
    reading: "Connected · reading battery…",
    preview: "Preview",
    connected: "Connected",
    dismiss: "Dismiss",
  },
  status: {
    starting: "Starting…",
    listening: "Listening for devices",
    bluetoothOff: "Bluetooth is off",
  },
  headset: {
    inEarLeft: "In ear: left",
    inEarRight: "In ear: right",
    inEarBoth: "In ear: left and right",
    notInEar: "Not in ear",
    showPopup: "Show popup",
    waiting: "Waiting for battery data…",
    noBattery: "Connected. This controller is not reporting its battery.",
    playstationHint: "Over Bluetooth, turn on “PlayStation battery over Bluetooth” below.",
  },
  dashboard: {
    yourEarbuds: "Your devices",
    empty: "Connect your earbuds or turn on your controller and they will show up here.",
    emptyHint: "Earbuds must be paired in Windows Settings › Bluetooth & devices first.",
    popup: "Popup",
    style: "Style",
    styleHint: "Compact fits like a Windows notification. Large adds the animated 3D model.",
    compact: "Compact",
    large: "Large",
    preview: "Preview",
    stem: "Stem earbuds",
    bean: "Stemless earbuds",
    headphones: "Headphones",
    gamepad: "Xbox controller",
    playstation: "PlayStation controller",
    hideAfter: "Hide after",
    modelColor: "Model color",
    customColor: "Custom color",
    showOnConnect: "Show when a device connects",
    lowBatteryAlert: "Low battery alert",
    lowBatteryHint: (level: number) => `Shows the popup once when a battery drops to ${level}%.`,
    alertLevel: "Alert level",
    playstationBattery: "PlayStation battery over Bluetooth",
    playstationBatteryHint:
      "Switches the controller to its full mode. Some games may stop detecting its buttons until you turn it off and on. Not needed over USB.",
    taskbarIndicators: "Show battery on the taskbar",
    taskbarIndicatorsHint:
      "One level per device, next to the tray icons. Earbuds show the bud with less battery. Click one to see its popup.",
    launchAtLogin: "Start BudPop when I sign in",
    disclaimer:
      "BudPop is not affiliated with Apple, Xiaomi, GameSir, Microsoft, Sony or any other device maker. Product names are trademarks of their respective owners.",
  },
  capture: {
    title: "Teach BudPop a new headset",
    hint: "Some earbuds (for example Redmi Buds) do not document how they broadcast their battery. Record what your earbuds send while you follow the steps, then share the file so support can be added. Bluetooth addresses are anonymised in the file.",
    steps: [
      "Put both earbuds in the case and close the lid. Wait 10 seconds.",
      "Open the lid and leave it open.",
      "Take one earbud out of the case.",
      "Take the other earbud out and let them connect to this PC.",
      "Write down the battery levels your phone (or the earbuds app) shows.",
    ],
    next: "Next step",
    start: "Start recording",
    openFolder: "Open captures folder",
    progress: (secs: number, packets: number) => `Recording · ${secs} s left · ${packets} packets`,
    saved: (path: string) => `Saved to ${path}`,
  },
};

type Messages = typeof en;

const es: Messages = {
  battery: {
    single: "Batería",
    left: "Izquierdo",
    leftShort: "I",
    right: "Derecho",
    rightShort: "D",
    case: "Estuche",
    charging: "Cargando",
    empty: "Vacía",
    low: "Baja",
    medium: "Media",
    full: "Llena",
  },
  sources: {
    none: "Esperando datos de batería",
    apple: "Señal de proximidad de Apple",
    fast_pair: "Señal de Google Fast Pair",
    xiaomi: "Señal de Xiaomi",
    controller: "Informado por el mando",
    windows: "Informado por Windows",
  },
  popup: {
    lowBattery: "Batería baja",
    reading: "Conectado · leyendo batería…",
    preview: "Vista previa",
    connected: "Conectado",
    dismiss: "Cerrar",
  },
  status: {
    starting: "Iniciando…",
    listening: "Buscando dispositivos",
    bluetoothOff: "Bluetooth está desactivado",
  },
  headset: {
    inEarLeft: "En el oído: izquierdo",
    inEarRight: "En el oído: derecho",
    inEarBoth: "En el oído: izquierdo y derecho",
    notInEar: "Fuera del oído",
    showPopup: "Mostrar aviso",
    waiting: "Esperando datos de batería…",
    noBattery: "Conectado. Este mando no está informando su batería.",
    playstationHint: "Por Bluetooth, activa «Batería de PlayStation por Bluetooth» más abajo.",
  },
  dashboard: {
    yourEarbuds: "Tus dispositivos",
    empty: "Conecta tus audífonos o enciende tu mando y aparecerán aquí.",
    emptyHint:
      "Primero debes emparejar los audífonos en Configuración de Windows › Bluetooth y dispositivos.",
    popup: "Aviso emergente",
    style: "Estilo",
    styleHint:
      "El compacto se ve como una notificación de Windows. El grande añade el modelo 3D animado.",
    compact: "Compacto",
    large: "Grande",
    preview: "Vista previa",
    stem: "Con tallo",
    bean: "Sin tallo",
    headphones: "De diadema",
    gamepad: "Mando Xbox",
    playstation: "Mando PlayStation",
    hideAfter: "Ocultar después de",
    modelColor: "Color del modelo",
    customColor: "Color personalizado",
    showOnConnect: "Mostrar al conectar un dispositivo",
    lowBatteryAlert: "Alerta de batería baja",
    lowBatteryHint: (level) => `Muestra el aviso una vez cuando una batería baja al ${level}%.`,
    alertLevel: "Nivel de alerta",
    playstationBattery: "Batería de PlayStation por Bluetooth",
    playstationBatteryHint:
      "Cambia el mando a su modo completo. Algunos juegos pueden dejar de detectar los botones hasta que lo apagues y enciendas. Por USB no hace falta.",
    taskbarIndicators: "Mostrar la batería en la barra de tareas",
    taskbarIndicatorsHint:
      "Un nivel por dispositivo, junto a los iconos del sistema. En los audífonos es el del lado con menos batería. Haz clic en uno para ver su aviso.",
    launchAtLogin: "Abrir BudPop al iniciar sesión",
    disclaimer:
      "BudPop no está afiliado a Apple, Xiaomi, GameSir, Microsoft, Sony ni a ningún otro fabricante. Los nombres de productos son marcas registradas de sus respectivos propietarios.",
  },
  capture: {
    title: "Enséñale a BudPop unos audífonos nuevos",
    hint: "Algunos audífonos (por ejemplo, los Redmi Buds) no documentan cómo transmiten su batería. Graba lo que envían tus audífonos mientras sigues los pasos y luego comparte el archivo para poder añadir compatibilidad. Las direcciones Bluetooth se anonimizan en el archivo.",
    steps: [
      "Guarda ambos audífonos en el estuche y cierra la tapa. Espera 10 segundos.",
      "Abre la tapa y déjala abierta.",
      "Saca un audífono del estuche.",
      "Saca el otro audífono y deja que se conecten a este PC.",
      "Anota los niveles de batería que muestra tu teléfono (o la app de los audífonos).",
    ],
    next: "Siguiente paso",
    start: "Iniciar grabación",
    openFolder: "Abrir carpeta de capturas",
    progress: (secs, packets) => `Grabando · quedan ${secs} s · ${packets} paquetes`,
    saved: (path) => `Guardado en ${path}`,
  },
};

/** Steps in English: they are written to the capture file, whatever the UI language. */
export const CAPTURE_NOTES = en.capture.steps;

let language: Language = "en";

/** Texts of the current language. Set by `initLanguage`, before mounting. */
export let t: Messages = en;

/** Asks the backend for the Windows display language. Call before mounting an app. */
export async function initLanguage() {
  try {
    language = await api.getLanguage();
  } catch (e) {
    console.error("cannot detect the language, using English", e);
  }
  t = language === "es" ? es : en;
  document.documentElement.lang = language;
}

/** Model name with its generation suffix translated. */
export function modelName(model: string): string {
  if (language !== "es") return model;
  return model.replace("(2nd gen)", "(2.ª gen.)").replace("(3rd gen)", "(3.ª gen.)");
}
