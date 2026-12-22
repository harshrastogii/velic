//! Interface language (Settings › General › Interface language): the
//! navigation, menus and library labels. Rows not listed stay in English.

use std::sync::atomic::{AtomicUsize, Ordering};

static LANG: AtomicUsize = AtomicUsize::new(0);

pub fn set_language(i: usize) {
    LANG.store(i, Ordering::Relaxed);
}

#[cfg(target_os = "macos")]
pub fn language() -> usize {
    LANG.load(Ordering::Relaxed)
}

// English, Deutsch, Español, Français, Italiano, 日本語, Português, Русский, 中文
const T: &[[&str; 9]] = &[
    ["Home", "Start", "Inicio", "Accueil", "Home", "ホーム", "Início", "Главная", "主页"],
    ["Videos", "Videos", "Vídeos", "Vidéos", "Video", "ビデオ", "Vídeos", "Видео", "视频"],
    ["Music", "Musik", "Música", "Musique", "Musica", "ミュージック", "Música", "Музыка", "音乐"],
    ["Network", "Netzwerk", "Red", "Réseau", "Rete", "ネットワーク", "Rede", "Сеть", "网络"],
    ["Playlists", "Wiedergabelisten", "Listas", "Listes de lecture", "Playlist", "プレイリスト", "Listas", "Плейлисты", "播放列表"],
    ["Recent", "Zuletzt", "Recientes", "Récents", "Recenti", "最近", "Recentes", "Недавние", "最近"],
    ["Add item", "Hinzufügen", "Añadir", "Ajouter", "Aggiungi", "追加", "Adicionar", "Добавить", "添加"],
    ["Open File(s)", "Datei(en) öffnen", "Abrir archivo(s)", "Ouvrir des fichiers", "Apri file", "ファイルを開く", "Abrir arquivo(s)", "Открыть файлы", "打开文件"],
    ["Open Folder", "Ordner öffnen", "Abrir carpeta", "Ouvrir un dossier", "Apri cartella", "フォルダを開く", "Abrir pasta", "Открыть папку", "打开文件夹"],
    ["Open Network Stream", "Netzwerkstream öffnen", "Abrir flujo de red", "Ouvrir un flux réseau", "Apri flusso di rete", "ネットワークストリームを開く", "Abrir transmissão de rede", "Открыть сетевой поток", "打开网络串流"],
    ["Open Disc", "Medium öffnen", "Abrir disco", "Ouvrir un disque", "Apri disco", "ディスクを開く", "Abrir disco", "Открыть диск", "打开光盘"],
    ["Open Capture Device", "Aufnahmegerät öffnen", "Abrir dispositivo de captura", "Ouvrir un périphérique de capture", "Apri periferica di acquisizione", "キャプチャデバイスを開く", "Abrir dispositivo de captura", "Открыть устройство захвата", "打开捕获设备"],
    ["Convert", "Konvertieren", "Convertir", "Convertir", "Converti", "変換", "Converter", "Конвертировать", "转换"],
    ["Open Recent", "Zuletzt geöffnet", "Abrir reciente", "Ouvrir récent", "Apri recenti", "最近使用した項目", "Abrir recente", "Недавние", "最近打开"],
    ["Keyboard Shortcuts", "Tastenkürzel", "Atajos de teclado", "Raccourcis clavier", "Scorciatoie da tastiera", "キーボードショートカット", "Atalhos de teclado", "Сочетания клавиш", "键盘快捷键"],
    ["Customize Player", "Player anpassen", "Personalizar reproductor", "Personnaliser le lecteur", "Personalizza lettore", "プレーヤーをカスタマイズ", "Personalizar player", "Настроить плеер", "自定义播放器"],
    ["Settings", "Einstellungen", "Ajustes", "Réglages", "Impostazioni", "設定", "Configurações", "Настройки", "设置"],
    ["About Velic", "Über Velic", "Acerca de Velic", "À propos de Velic", "Informazioni su Velic", "Velicについて", "Sobre o Velic", "О Velic", "关于 Velic"],
    ["Play", "Wiedergabe", "Reproducir", "Lecture", "Riproduci", "再生", "Reproduzir", "Воспроизвести", "播放"],
    ["Pause", "Pause", "Pausa", "Pause", "Pausa", "一時停止", "Pausar", "Пауза", "暂停"],
    ["Stop", "Stopp", "Detener", "Arrêter", "Ferma", "停止", "Parar", "Стоп", "停止"],
    ["Previous Item", "Vorheriger Titel", "Anterior", "Précédent", "Precedente", "前へ", "Anterior", "Предыдущий", "上一个"],
    ["Next Item", "Nächster Titel", "Siguiente", "Suivant", "Successivo", "次へ", "Próximo", "Следующий", "下一个"],
    ["Record", "Aufnehmen", "Grabar", "Enregistrer", "Registra", "録画", "Gravar", "Запись", "录制"],
    ["Stop Recording", "Aufnahme beenden", "Detener grabación", "Arrêter l'enregistrement", "Ferma registrazione", "録画を停止", "Parar gravação", "Остановить запись", "停止录制"],
    ["Hide UI", "Oberfläche ausblenden", "Ocultar interfaz", "Masquer l'interface", "Nascondi interfaccia", "UIを隠す", "Ocultar interface", "Скрыть интерфейс", "隐藏界面"],
    ["Show UI", "Oberfläche zeigen", "Mostrar interfaz", "Afficher l'interface", "Mostra interfaccia", "UIを表示", "Mostrar interface", "Показать интерфейс", "显示界面"],
    ["Playback", "Wiedergabe", "Reproducción", "Lecture", "Riproduzione", "再生", "Reprodução", "Воспроизведение", "播放"],
    ["Video", "Video", "Vídeo", "Vidéo", "Video", "ビデオ", "Vídeo", "Видео", "视频"],
    ["Audio", "Audio", "Audio", "Audio", "Audio", "オーディオ", "Áudio", "Аудио", "音频"],
    ["Subtitle", "Untertitel", "Subtítulos", "Sous-titres", "Sottotitoli", "字幕", "Legendas", "Субтитры", "字幕"],
    ["More Settings", "Weitere Einstellungen", "Más ajustes", "Plus de réglages", "Altre impostazioni", "その他の設定", "Mais configurações", "Другие настройки", "更多设置"],
    ["Playlist", "Wiedergabeliste", "Lista", "Liste de lecture", "Playlist", "プレイリスト", "Lista", "Плейлист", "播放列表"],
    ["Open Media", "Medien öffnen", "Abrir medio", "Ouvrir un média", "Apri media", "メディアを開く", "Abrir mídia", "Открыть медиа", "打开媒体"],
    ["Songs", "Titel", "Canciones", "Titres", "Brani", "曲", "Músicas", "Песни", "歌曲"],
    ["Albums", "Alben", "Álbumes", "Albums", "Album", "アルバム", "Álbuns", "Альбомы", "专辑"],
    ["Artists", "Künstler", "Artistas", "Artistes", "Artisti", "アーティスト", "Artistas", "Исполнители", "艺人"],
    ["Genres", "Genres", "Géneros", "Genres", "Generi", "ジャンル", "Gêneros", "Жанры", "流派"],
    ["Favourites", "Favoriten", "Favoritos", "Favoris", "Preferiti", "お気に入り", "Favoritos", "Избранное", "收藏"],
    ["All", "Alle", "Todo", "Tout", "Tutti", "すべて", "Todos", "Все", "全部"],
    ["Search", "Suchen", "Buscar", "Rechercher", "Cerca", "検索", "Pesquisar", "Поиск", "搜索"],
    ["items", "Elemente", "elementos", "éléments", "elementi", "項目", "itens", "элементов", "项"],
];

type Row = [&'static str; 8];

/// English text → its 8 translations (the table above plus translations.tsv).
fn table() -> &'static std::collections::HashMap<&'static str, Row> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<&'static str, Row>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        let unescape = |s: &'static str| -> &'static str {
            if s.contains("\\n") {
                Box::leak(s.replace("\\n", "\n").into_boxed_str())
            } else {
                s
            }
        };
        for line in include_str!("translations.tsv").lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let c: Vec<&'static str> = line.split('\t').collect();
            if c.len() == 9 {
                let mut row = [""; 8];
                for (i, v) in c[1..].iter().enumerate() {
                    row[i] = unescape(v);
                }
                m.insert(unescape(c[0]), row);
            }
        }
        for r in T {
            let mut row = [""; 8];
            row.copy_from_slice(&r[1..]);
            m.insert(r[0], row);
        }
        m
    })
}

/// `s` in the interface language (unchanged when there is no translation).
/// "Name…" and "Name:" follow "Name".
pub fn tr<'a>(s: &'a str) -> &'a str {
    let l = LANG.load(Ordering::Relaxed).min(8);
    if l == 0 || s.is_empty() {
        return s;
    }
    if let Some(r) = table().get(s) {
        return r[l - 1];
    }
    for tail in ["\u{2026}", "...", ":"] {
        if let Some(stem) = s.strip_suffix(tail) {
            if let Some(r) = table().get(stem.trim_end()) {
                // made once per text and language, then reused
                static MADE: std::sync::Mutex<Option<std::collections::HashMap<(usize, String), &'static str>>> = std::sync::Mutex::new(None);
                let mut g = MADE.lock().unwrap_or_else(|e| e.into_inner());
                let made = g.get_or_insert_with(Default::default);
                let key = (l, s.to_string());
                let v = *made.entry(key).or_insert_with(|| {
                    let sep = if tail == ":" && l == 3 { " :" } else if tail == ":" && (l == 5 || l == 8) { "：" } else { tail };
                    Box::leak(format!("{}{}", r[l - 1], sep).into_boxed_str())
                });
                return v;
            }
        }
    }
    s
}

/// Any painted text in the interface language (exact matches only, so file
/// names and other content stay as they are).
pub fn trs(s: impl ToString) -> String {
    let s = s.to_string();
    if LANG.load(Ordering::Relaxed) == 0 {
        return s;
    }
    let t = tr(&s);
    if t.len() == s.len() && t == s {
        s
    } else {
        t.to_string()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_row_is_complete() {
        for (n, line) in include_str!("translations.tsv").lines().enumerate() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let c: Vec<&str> = line.split('\t').collect();
            assert_eq!(c.len(), 9, "line {} has {} columns", n + 1, c.len());
            assert!(c.iter().all(|v| !v.trim().is_empty()), "line {} has an empty cell", n + 1);
        }
    }

    #[test]
    fn translates_with_ellipsis() {
        super::set_language(1);
        assert_eq!(super::tr("Settings"), "Einstellungen");
        assert_eq!(super::tr("Close"), "Schließen");
        assert_eq!(super::tr("Open Folder\u{2026}"), "Ordner öffnen \u{2026}");
        assert_eq!(super::tr("Show in Finder\u{2026}"), "Im Finder zeigen\u{2026}");
        assert_eq!(super::tr("my-file.mkv"), "my-file.mkv");
        super::set_language(0);
    }
}
