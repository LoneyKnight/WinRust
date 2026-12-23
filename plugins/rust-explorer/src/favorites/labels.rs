use winrust_common::t;

pub(crate) fn new_group() -> &'static str {
    t!("Новая группа…", "New group…", ja: "新しいグループ…", pt: "Novo grupo…", zh: "新建分组…",
        cs: "Nová skupina…", es: "Nuevo grupo…", de: "Neue Gruppe…", fr: "Nouveau groupe…", tr: "Yeni grup…", tw: "新增群組…", ko: "새 그룹…")
}

pub(crate) fn rename_group() -> &'static str {
    t!("Переименовать группу…", "Rename group…", ja: "グループ名を変更…", pt: "Renomear grupo…", zh: "重命名分组…",
        cs: "Přejmenovat skupinu…", es: "Cambiar nombre del grupo…", de: "Gruppe umbenennen…", fr: "Renommer le groupe…", tr: "Grubu yeniden adlandır…", tw: "重新命名群組…", ko: "그룹 이름 바꾸기…")
}

pub(crate) fn remove_group() -> &'static str {
    t!("Удалить группу…", "Remove group…", ja: "グループを削除…", pt: "Remover grupo…", zh: "移除分组…",
        cs: "Odebrat skupinu…", es: "Quitar grupo…", de: "Gruppe entfernen…", fr: "Retirer le groupe…", tr: "Grubu kaldır…", tw: "移除群組…", ko: "그룹 제거…")
}

pub(crate) fn confirm_remove() -> &'static str {
    t!("Удалить эту группу и все её ярлыки? Папки на диске сохранятся.", "Remove this group and its shortcuts? Folders on disk will be kept.", ja: "このグループとグループ内のショートカットを削除しますか？ ディスク上のフォルダーは残ります。", pt: "Remover este grupo e seus atalhos? As pastas no disco serão mantidas.", zh: "移除此分组和组内所有快捷入口？磁盘上的文件夹会保留。",
        cs: "Odebrat tuto skupinu a její zástupce? Složky na disku zůstanou zachovány.", es: "¿Quitar este grupo y sus accesos directos? Las carpetas del disco se conservarán.", de: "Diese Gruppe und ihre Verknüpfungen entfernen? Die Ordner auf dem Datenträger bleiben erhalten.", fr: "Retirer ce groupe et ses raccourcis ? Les dossiers sur le disque seront conservés.", tr: "Bu grup ve kısayolları kaldırılsın mı? Diskteki klasörler korunacak.", tw: "移除此群組及其中的所有捷徑？磁碟上的資料夾會保留。", ko: "이 그룹과 그룹 내 바로 가기를 제거할까요? 디스크의 폴더는 그대로 유지됩니다.")
}

pub(crate) fn add_folder() -> &'static str {
    t!("Выбрать папку…", "Choose folder…", ja: "フォルダーを選択…", pt: "Escolher pasta…", zh: "选择文件夹…",
        cs: "Vybrat složku…", es: "Elegir carpeta…", de: "Ordner auswählen…", fr: "Choisir un dossier…", tr: "Klasör seç…", tw: "選擇資料夾…", ko: "폴더 선택…")
}

pub(crate) fn add_current() -> &'static str {
    t!("Добавить текущую папку", "Add current folder", ja: "現在のフォルダーを追加", pt: "Adicionar pasta atual", zh: "添加当前文件夹",
        cs: "Přidat aktuální složku", es: "Añadir carpeta actual", de: "Aktuellen Ordner hinzufügen", fr: "Ajouter le dossier actuel", tr: "Geçerli klasörü ekle", tw: "新增目前的資料夾", ko: "현재 폴더 추가")
}

pub(crate) fn add_to() -> &'static str {
    t!("Добавить в группу…", "Add to group…", ja: "グループに追加…", pt: "Adicionar ao grupo…", zh: "添加到分组…",
        cs: "Přidat do skupiny…", es: "Añadir al grupo…", de: "Zu Gruppe hinzufügen…", fr: "Ajouter au groupe…", tr: "Gruba ekle…", tw: "新增至群組…", ko: "그룹에 추가…")
}

pub(crate) fn up() -> &'static str {
    t!("Переместить вверх", "Move up", ja: "上へ移動", pt: "Mover para cima", zh: "上移",
        cs: "Přesunout nahoru", es: "Subir", de: "Nach oben", fr: "Monter", tr: "Yukarı taşı", tw: "上移", ko: "위로 이동")
}

pub(crate) fn down() -> &'static str {
    t!("Переместить вниз", "Move down", ja: "下へ移動", pt: "Mover para baixo", zh: "下移",
        cs: "Přesunout dolů", es: "Bajar", de: "Nach unten", fr: "Descendre", tr: "Aşağı taşı", tw: "下移", ko: "아래로 이동")
}

pub(crate) fn alias() -> &'static str {
    t!("Изменить отображаемое имя…", "Edit name…", ja: "表示名を編集…", pt: "Editar nome de exibição…", zh: "编辑显示名称…",
        cs: "Upravit zobrazovaný název…", es: "Editar nombre para mostrar…", de: "Anzeigenamen bearbeiten…", fr: "Modifier le nom affiché…", tr: "Görünen adı düzenle…", tw: "編輯顯示名稱…", ko: "표시 이름 편집…")
}

pub(crate) fn change_target() -> &'static str {
    t!("Изменить целевую папку…", "Change folder…", ja: "リンク先のフォルダーを変更…", pt: "Alterar pasta de destino…", zh: "更改目标文件夹…",
        cs: "Změnit cílovou složku…", es: "Cambiar carpeta de destino…", de: "Zielordner ändern…", fr: "Changer le dossier cible…", tr: "Hedef klasörü değiştir…", tw: "變更目標資料夾…", ko: "대상 폴더 변경…")
}

pub(crate) fn unlink() -> &'static str {
    t!("Убрать из группы", "Remove from group", ja: "グループから削除", pt: "Remover do grupo", zh: "从分组移除",
        cs: "Odebrat ze skupiny", es: "Quitar del grupo", de: "Aus Gruppe entfernen", fr: "Retirer du groupe", tr: "Gruptan kaldır", tw: "從群組移除", ko: "그룹에서 제거")
}

pub(crate) fn duplicate() -> &'static str {
    t!("Это имя группы уже занято или папка уже есть в группе.", "This group name or folder is already in use.", ja: "このグループ名は既に使用中か、フォルダーが既にグループにあります。", pt: "Este nome de grupo já existe ou a pasta já está no grupo.", zh: "分组名称已存在，或文件夹已在组内。",
        cs: "Tento název skupiny se již používá nebo složka již ve skupině je.", es: "El nombre del grupo ya existe o la carpeta ya está en el grupo.", de: "Der Gruppenname ist vergeben oder der Ordner ist bereits in der Gruppe.", fr: "Ce nom de groupe est déjà utilisé ou le dossier figure déjà dans le groupe.", tr: "Bu grup adı zaten kullanılıyor veya klasör zaten grupta.", tw: "群組名稱已存在，或資料夾已在群組內。", ko: "이미 사용 중인 그룹 이름이거나 그룹에 이미 있는 폴더입니다.")
}

pub(crate) fn invalid() -> &'static str {
    t!("Введите допустимое имя группы или путь к папке.", "Enter a valid group name or folder.", ja: "有効なグループ名またはフォルダーのパスを入力してください。", pt: "Digite um nome de grupo ou caminho de pasta válido.", zh: "请输入有效的分组名或文件夹路径。",
        cs: "Zadejte platný název skupiny nebo cestu ke složce.", es: "Escriba un nombre de grupo o una ruta de carpeta válidos.", de: "Geben Sie einen gültigen Gruppennamen oder Ordnerpfad ein.", fr: "Saisissez un nom de groupe ou un chemin de dossier valide.", tr: "Geçerli bir grup adı veya klasör yolu girin.", tw: "請輸入有效的群組名稱或資料夾路徑。", ko: "올바른 그룹 이름이나 폴더 경로를 입력하세요.")
}

pub(crate) fn save_error() -> &'static str {
    t!("Не удалось обновить группы папок.", "Could not update folder groups.", ja: "フォルダーグループを更新できませんでした。", pt: "Não foi possível atualizar os grupos de pastas.", zh: "无法更新文件夹分组。",
        cs: "Skupiny složek se nepodařilo aktualizovat.", es: "No se pudieron actualizar los grupos de carpetas.", de: "Die Ordnergruppen konnten nicht aktualisiert werden.", fr: "Impossible de mettre à jour les groupes de dossiers.", tr: "Klasör grupları güncellenemedi.", tw: "無法更新資料夾群組。", ko: "폴더 그룹을 업데이트할 수 없습니다.")
}

pub(crate) fn group_options() -> &'static str {
    t!("Параметры группы", "Group options", ja: "グループのオプション", pt: "Opções do grupo", zh: "分组选项",
        cs: "Možnosti skupiny", es: "Opciones del grupo", de: "Gruppenoptionen", fr: "Options du groupe", tr: "Grup seçenekleri", tw: "群組選項", ko: "그룹 옵션")
}

pub(crate) fn add() -> &'static str {
    t!("Добавить папку", "Add folder", ja: "フォルダーを追加", pt: "Adicionar pasta", zh: "添加文件夹",
        cs: "Přidat složku", es: "Añadir carpeta", de: "Ordner hinzufügen", fr: "Ajouter un dossier", tr: "Klasör ekle", tw: "新增資料夾", ko: "폴더 추가")
}

pub(crate) fn not_found() -> &'static str {
    t!("Папка недоступна", "Folder unavailable", ja: "フォルダーを利用できません", pt: "Pasta indisponível", zh: "文件夹不可用",
        cs: "Složka není dostupná", es: "Carpeta no disponible", de: "Ordner nicht verfügbar", fr: "Dossier indisponible", tr: "Klasöre erişilemiyor", tw: "資料夾無法使用", ko: "폴더를 사용할 수 없음")
}

pub(crate) fn move_to() -> &'static str {
    t!("Переместить в группу", "Move to group", ja: "グループに移動", pt: "Mover para o grupo", zh: "移动到分组",
        cs: "Přesunout do skupiny", es: "Mover al grupo", de: "In Gruppe verschieben", fr: "Déplacer vers le groupe", tr: "Gruba taşı", tw: "移動至群組", ko: "그룹으로 이동")
}
