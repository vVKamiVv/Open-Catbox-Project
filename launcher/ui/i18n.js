// The launcher's own texts in English and Simplified Chinese, and which of the two shows: the system's language, or the
// one picked in Settings (`ui_language` in launcher.json). Loaded before app.js and music.js, which use t(), said(),
// setText() and setLanguage(). Static texts are in index.html in English, marked with the data-i18n attributes that
// applyI18n() reads. launcher/tests/ui_texts.rs checks the tables against the page, the scripts and the Rust sources.
"use strict";

// The languages, in the order of each entry's texts, and what they are for <html lang> (style.css goes by it)
const UI_LANGUAGES = ["en", "zh"];
const HTML_LANG = { en: "en", zh: "zh-CN" };

// key: [English, Simplified Chinese], one entry a line, in JSON's form (the test reads it so). {name} is filled in by
// t(); in a text for data-i18n-html, {1}, {2}… are the element's own child elements.
const TEXTS = {
  // shared
  "common.browse": ["Browse…", "浏览…"],
  "common.cancel": ["Cancel", "取消"],
  "common.checkUpdates": ["Check for updates", "检查更新"],
  "common.checking": ["Checking…", "正在检查…"],
  "common.close": ["Close", "关闭"],
  "common.create": ["Create", "创建"],
  "common.delete": ["Delete", "删除"],
  "common.error": ["{error}", "出错了：{error}"],
  "common.notChosen": ["Not chosen", "未选择"],
  "common.off": ["Off", "关闭"],
  "common.rename": ["Rename", "重命名"],
  "common.showFolder": ["Show folder", "打开文件夹"],
  "common.step": ["{step}… {percent}", "{step}… {percent}"],
  "files.all": ["All files", "所有文件"],
  "files.game": ["Switch game (NSP, XCI, NUP)", "Switch 游戏（NSP、XCI、NUP）"],
  "files.keys": ["Key file", "密钥文件"],
  "files.update": ["Switch package (NSP)", "Switch 安装包（NSP）"],
  "files.zip": ["Zip archive", "Zip 压缩包"],

  // installing the launcher
  "install.desktop": ["Desktop shortcut", "创建桌面快捷方式"],
  "install.folder": ["Install folder", "安装文件夹"],
  "install.lead": ["Installs for this Windows user, no administrator rights needed. Your settings, game data and saves are kept in this folder.", "仅为当前 Windows 用户安装，无需管理员权限。设置、游戏数据和存档都保存在这个文件夹里。"],
  "install.menu": ["Start menu shortcut", "创建开始菜单快捷方式"],
  "install.note": ["Updates itself. Uninstall from Installed apps.", "启动器会自动更新。可在系统的“已安装的应用”中卸载。"],
  "install.pick": ["Choose where to install Open Catbox", "选择 Open Catbox 的安装位置"],
  "install.size": ["about 11 GB with the game data", "连同游戏数据约 11 GB"],
  "install.start": ["Install", "安装"],
  "install.title": ["Install Open Catbox", "安装 Open Catbox"],

  // uninstalling it
  "uninstall.data": ["Also delete the game data, languages, mods, saves and screenshots", "同时删除游戏数据、语言文件、Mod、存档和截图"],
  "uninstall.dataDir": ["Game data:", "游戏数据："],
  "uninstall.done": ["Open Catbox was removed. Farewell.", "Open Catbox 已移除。后会有期。"],
  "uninstall.lead": ["Removes Open Catbox from {1}.", "将从 {1} 移除 Open Catbox。"],
  "uninstall.saves": ["Saves:", "存档："],
  "uninstall.start": ["Uninstall", "卸载"],
  "uninstall.title": ["Leave the island?", "要离开这座岛吗？"],
  "uninstall.working": ["Uninstalling…", "正在卸载…"],

  // moving in from %APPDATA%
  "migrate.failed": ["Some settings could not be brought over: {error}", "部分设置未能迁移过来：{error}"],
  "migrate.kicker": ["One moment", "请稍候"],
  "migrate.lead": ["Moving your game data here. Keep the launcher open.", "正在把游戏数据搬到这里，请不要关闭启动器。"],
  "migrate.title": ["Moving in", "正在搬入"],
  "notice.kicker": ["A new home", "新的住处"],
  "notice.ok": ["OK", "好的"],
  "notice.text": ["Your settings are now in {home}.\n{more}", "你的设置现在保存在 {home}。\n{more}"],
  "notice.title": ["Everything is in one folder now", "所有内容现在都在同一个文件夹里"],

  // setting the game up
  "setup.back": ["Back", "返回"],
  "setup.checking": ["Checking data.rom…", "正在检查 data.rom…"],
  "setup.chooseGame": ["Choose your game.", "请选择游戏文件。"],
  "setup.chooseGameAndKeys": ["Choose your game and prod.keys.", "请选择游戏文件和 prod.keys。"],
  "setup.continue": ["Continue", "继续"],
  "setup.copy": ["Copy it here", "复制到这里"],
  "setup.copying": ["Copying the game data…", "正在复制游戏数据…"],
  "setup.existing": ["Use an existing game folder", "使用已有的游戏文件夹"],
  "setup.existingNote": ["with data.rom", "内含 data.rom"],
  "setup.game": ["Your game", "游戏本体"],
  "setup.gameTypes": [".nsp, .xci or .nup", ".nsp、.xci 或 .nup"],
  "setup.kicker": ["First-time setup", "首次设置"],
  "setup.known": ["Game data OK.", "游戏数据正常。"],
  "setup.lead": ["Choose the files dumped from your Switch.", "请选择从你的 Switch 导出的文件。"],
  "setup.optional": ["optional", "可选"],
  "setup.or": ["or", "或"],
  "setup.pickExisting": ["Choose the folder with data.rom", "选择包含 data.rom 的文件夹"],
  "setup.ready": ["The game data is ready.", "游戏数据已准备就绪。"],
  "setup.readyBut": ["The game data is ready.\n{warnings}", "游戏数据已准备就绪。\n{warnings}"],
  "setup.required": ["required", "必需"],
  "setup.savedTo": ["Saved to {1}.", "数据将保存到 {1}。"],
  "setup.space": ["The game data takes about 11 GB on this device.\n\nUninstalling the app deletes it, and your saves with it. Export saves you want to keep first (Saves tab).", "游戏数据会占用此设备约 11 GB 空间。\n\n卸载应用会同时删除游戏数据和存档。想保留的存档请先在“存档”页导出。"],
  "setup.spaceTitle": ["Before setup", "设置之前"],
  "setup.start": ["Begin setup", "开始设置"],
  "setup.title": ["Bring your copy to the island", "把你的游戏带到岛上来"],
  "setup.unknown": ["Unknown data.rom version. It may still work.", "未知版本的 data.rom，不过也许仍能使用。"],
  "setup.update": ["1.0.3 update NSP", "1.0.3 更新 NSP"],
  "setup.updateNote": ["optional, for Japanese", "可选，日语需要"],
  "setup.useThere": ["Use it where it is", "在原位置使用"],
  "setup.working": ["This takes a few minutes. Keep the launcher open.", "需要几分钟时间，请不要关闭启动器。"],

  // the menu down the left
  "nav.about": ["About", "关于"],
  "nav.history": ["Version history", "版本历史"],
  "nav.installed": ["installed", "已安装"],
  "nav.label": ["Launcher sections", "启动器栏目"],
  "nav.languages": ["Languages", "语言"],
  "nav.mods": ["Mods", "Mod"],
  "nav.music": ["Music", "音乐"],
  "nav.play": ["Play", "开始"],
  "nav.saves": ["Saves", "存档"],
  "nav.screenshots": ["Screenshots", "截图"],
  "nav.settings": ["Settings", "设置"],

  // Play
  "play.anyway": ["Play anyway", "仍然开始"],
  "play.begin": ["Shall we begin?", "要开始吗？"],
  "play.begun": ["{who} is {time} in. Shall we continue?", "{who}已进行 {time}。要继续吗？"],
  "play.begunOn": ["{who} is {time} in, last saved {date}. Shall we continue?", "{who}已进行 {time}，上次保存于 {date}。要继续吗？"],
  "play.kicker": ["Umineko · The Symphony of Catbox and Dreams", "海猫鸣泣之时咲 · 猫箱与梦想的交响曲"],
  "play.language": ["Language", "语言"],
  "play.mainSave": ["Your main save", "你的主存档"],
  "play.modsChanged": ["Story mods changed", "剧情 Mod 有变动"],
  "play.namedSave": ["\"{name}\"", "存档“{name}”"],
  "play.new": ["{who} has not been started yet. Shall we begin?", "{who}还没有开始。要开始吗？"],
  "play.save": ["Save", "存档"],
  "play.start": ["▶ Play", "▶ 开始游戏"],
  "play.starting": ["The game is starting…", "游戏正在启动…"],
  "play.tagline": ["Without love,{1}it cannot be seen.", "没有爱，{1}就看不见。"],

  // the game's languages: the picker on Play and the Languages cards
  "lang.available": ["{version} available", "有新版本 {version}"],
  "lang.chinese": ["Chinese", "简体中文"],
  "lang.download": ["Download", "下载"],
  "lang.downloading": ["Downloading…", "下载中…"],
  "lang.enAbout": ["The full English translation.", "完整的英文翻译。"],
  "lang.enCredits": ["By &Olga and contributors.", "由 &Olga 及贡献者制作。"],
  "lang.english": ["English", "英语"],
  "lang.enxAbout": ["Catbox English with fixes, up to Episode 7.", "Catbox English 的修订版，目前修订到 EP7。"],
  "lang.enxCredits": ["By Foxdear, based on Catbox English.", "由 Foxdear 在 Catbox English 的基础上制作。"],
  "lang.fromFolder": ["From folder…", "从文件夹安装…"],
  "lang.installZip": ["Install from .zip…", "从 .zip 安装…"],
  "lang.installed": ["Installed {version}", "已安装 {version}"],
  "lang.installing": ["Installing…", "安装中…"],
  "lang.jaAbout": ["The original text. Needs the 1.0.3 update.", "日文原文。需要 1.0.3 更新。"],
  "lang.jaCredits": ["By Ryukishi07 / 07th Expansion and Entergram.", "由龙骑士07 / 07th Expansion 与 Entergram 制作。"],
  "lang.jaNeeds": ["Japanese needs the 1.0.3 update from your dump", "日语需要你导出的 1.0.3 更新"],
  "lang.japanese": ["Japanese", "日语"],
  "lang.kicker": ["III · The tongues", "III · 诸国之言"],
  "lang.notInstalled": ["Not installed", "未安装"],
  "lang.note": ["The launcher downloads the Switch fan translations from their authors. Please don't contact the translators for help with Open Catbox.", "启动器直接从作者处下载 Switch 版同人翻译。请不要就 Open Catbox 的问题联系译者。"],
  "lang.chooseEdition": ["Choose edition", "选择版本"],
  "lang.basic": ["Basic", "基础版"],
  "lang.restored": ["Restored", "还原版"],
  "lang.original": ["Original", "原版"],
  "lang.pickFolder": ["Choose the unpacked patch folder", "选择解压后的汉化补丁文件夹"],
  "lang.pickZip": ["Choose the patch's .zip", "选择汉化补丁 .zip"],
  "lang.reinstall": ["Reinstall", "重新安装"],
  "lang.reinstallZip": ["Reinstall from .zip…", "从 .zip 重新安装…"],
  "lang.repository": ["Repository", "仓库"],
  "lang.setUp": ["Set up", "设置"],
  "lang.setUpAgain": ["Set up again", "重新设置"],
  "lang.update": ["Update", "更新"],
  "lang.upToDate": ["up to date", "已是最新"],
  "lang.website": ["Website", "官网"],
  "lang.zhAbout": ["Download Basic or Restored from SNSTeam on MEGA, or import a ZIP or folder. Switching editions replaces the installed Chinese patch.", "从日不落汉化组的 MEGA 下载基础版或还原版，也可导入 ZIP 或文件夹。切换版本会替换当前汉化补丁。"],
  "lang.zhAboutPhone": ["Download Basic or Restored from SNSTeam on MEGA, or import a ZIP. Switching editions replaces the installed Chinese patch.", "从日不落汉化组的 MEGA 下载基础版或还原版，也可导入 ZIP。切换版本会替换当前汉化补丁。"],
  "lang.zhCredits": ["By SNSTeam.", "由日不落汉化组（SNSTeam）制作。"],
  "lang.zhVariant": ["SNSTeam", "日不落汉化"],

  // Music
  "music.add": ["Add to a playlist", "添加到歌单"],
  "music.all": ["All tracks", "全部曲目"],
  "music.empty": ["Empty. Add tracks with + in All tracks.", "歌单是空的。在“全部曲目”中点 + 添加曲目。"],
  "music.kicker": ["II · The music box", "II · 音乐盒"],
  "music.nameEmpty": ["Type a name.", "请输入名称。"],
  "music.nameTaken": ["There is already a playlist with that name.", "已有同名的歌单。"],
  "music.new": ["New", "新建"],
  "music.newPlaylist": ["New playlist…", "新建歌单…"],
  "music.next": ["Next track", "下一首"],
  "music.noSound": ["The music didn't start (audio {state}). Pick the track again.", "音乐没有开始播放（音频状态：{state}）。请重新选择曲目。"],
  "music.pick": ["Pick a track", "请选择曲目"],
  "music.playPause": ["Play or pause", "播放或暂停"],
  "music.playlist": ["Playlist", "歌单"],
  "music.playlistName": ["Playlist name", "歌单名称"],
  "music.position": ["Position in the track", "播放进度"],
  "music.previous": ["Previous track", "上一首"],
  "music.remove": ["Remove from the playlist", "从歌单中移除"],
  "music.repeat": ["Repeat", "循环播放"],
  "music.repeatAll": ["Repeat: the list", "循环：列表"],
  "music.repeatOff": ["Repeat: off", "循环：关"],
  "music.repeatOne": ["Repeat: this track", "循环：单曲"],
  "music.save": ["Save", "保存"],
  "music.search": ["Search the soundtrack", "搜索原声音乐"],
  "music.searchLabel": ["Search the tracks", "搜索曲目"],
  "music.shuffle": ["Shuffle", "随机播放"],
  "music.shuffleOff": ["Shuffle: off", "随机：关"],
  "music.shuffleOn": ["Shuffle: on", "随机：开"],
  "music.sure": ["Sure?", "确定？"],
  "music.volume": ["Volume", "音量"],

  // Saves
  "saves.auto": ["Auto", "自动"],
  "saves.automatic": ["automatic", "自动"],
  "saves.backUp": ["Back up now", "立即备份"],
  "saves.backedUp": ["Backed up.", "已备份。"],
  "saves.backups": ["Backups", "备份"],
  "saves.backupsNote": ["One is made each time you press Play. The last 10 of those are kept; the ones you make stay until you delete them.", "每次点击“开始游戏”时会自动备份一次，保留最近 10 份。你手动创建的备份会一直保留，直到你将其删除。"],
  "saves.countMany": ["{count} saves", "{count} 个存档"],
  "saves.countOne": ["1 save", "1 个存档"],
  "saves.created": ["\"{name}\" is ready. The game starts from the beginning with it.", "“{name}”已就绪。使用它时，游戏会从头开始。"],
  "saves.defaultName": ["Save {n}", "存档 {n}"],
  "saves.deleteBackup": ["Delete backup", "删除备份"],
  "saves.deleteBackupAsk": ["Delete the backup from {date}? This cannot be undone.", "要删除 {date} 的备份吗？此操作无法撤销。"],
  "saves.deleteBackupDone": ["Backup deleted.", "备份已删除。"],
  "saves.deleteMore": ["Delete…", "删除…"],
  "saves.deleteSave": ["Delete save", "删除存档"],
  "saves.deleteSaveAsk": ["Delete the save \"{name}\" and its backups? This cannot be undone.", "要删除存档“{name}”及其备份吗？此操作无法撤销。"],
  "saves.deleteSaveDone": ["\"{name}\" was deleted. The main save is picked now.", "“{name}”已删除，现已选中主存档。"],
  "saves.export": ["Export…", "导出…"],
  "saves.exportTitle": ["Export the save", "导出存档"],
  "saves.exported": ["Exported.", "已导出。"],
  "saves.file": ["Save file", "存档文件"],
  "saves.import": ["Import…", "导入…"],
  "saves.importAsk": ["Import \"{name}\" as your save?\n\nYour current save is backed up first.", "要将“{name}”导入为你的存档吗？\n\n会先备份当前存档。"],
  "saves.importNow": ["Import", "导入"],
  "saves.importPick": ["Choose a SAVEDATA file", "选择 SAVEDATA 文件"],
  "saves.importTitle": ["Import save", "导入存档"],
  "saves.imported": ["Save imported. The old one is in the backups.", "存档已导入。旧存档在备份中。"],
  "saves.kicker": ["IV · The ledger", "IV · 账簿"],
  "saves.lastSaved": ["last saved {date}", "上次保存 {date}"],
  "saves.main": ["Main save", "主存档"],
  "saves.newName": ["New name", "新名称"],
  "saves.newSave": ["New save…", "新建存档…"],
  "saves.newSaveName": ["Name of the new save", "新存档的名称"],
  "saves.noBackups": ["No backups yet.", "还没有备份。"],
  "saves.noSave": ["No save yet. It appears once you play.", "还没有存档。开始游戏后会出现在这里。"],
  "saves.notASave": ["\"{name}\" is not a save. Open a SAVEDATA file, or a mod's .zip.", "“{name}”不是存档。请打开 SAVEDATA 文件或 Mod 的 .zip。"],
  "saves.notStarted": ["not started", "未开始"],
  "saves.nothingNew": ["Nothing changed since the last backup.", "上次备份后没有变化。"],
  "saves.played": ["{time} played", "已玩 {time}"],
  "saves.renameMore": ["Rename…", "重命名…"],
  "saves.renamed": ["Renamed.", "已重命名。"],
  "saves.restore": ["Restore", "恢复"],
  "saves.restoreAsk": ["Replace your save with the backup from {date}?\n\nYour current save is backed up first.", "要用 {date} 的备份替换当前存档吗？\n\n会先备份当前存档。"],
  "saves.restoreTitle": ["Restore backup", "恢复备份"],
  "saves.restored": ["Backup restored.", "备份已恢复。"],
  "saves.select": ["Save", "存档"],
  "saves.slot": ["Slot {n}", "存档位 {n}"],
  "saves.unreadable": ["Cannot be read.", "无法读取。"],
  "time.hours": ["{h} h {m} min", "{h} 小时 {m} 分钟"],
  "time.minutes": ["{m} min", "{m} 分钟"],

  // Saves: the story's progress (the episodes' names stay English in every language, as in the game)
  "progress.episode": ["Episode {n}", "EP{n}"],
  "progress.episodes": ["Episodes", "各章节"],
  "progress.finished": ["finished", "已通关"],
  "progress.finishedOf": ["{got} of {count} finished", "已通关 {got}/{count}"],
  "progress.galleries": ["Galleries", "鉴赏"],
  "progress.hane": ["Hane", "羽"],
  "progress.locked": ["Locked", "未解锁"],
  "progress.movies": ["Movies", "影片"],
  "progress.music": ["Music", "音乐"],
  "progress.of": ["{got} of {count}", "{got} / {count}"],
  "progress.others": ["Other stories", "其他故事"],
  "progress.pictures": ["Pictures", "图片"],
  "progress.read": ["{percent}% of the story read.", "已阅读全部剧情的 {percent}%。"],
  "progress.reading": ["Reading the story…", "正在读取剧情进度…"],
  "progress.saku": ["Saku", "咲"],
  "progress.teaParty": ["Tea Party", "茶会"],
  "progress.title": ["Progress", "进度"],
  "progress.tsubasa": ["Tsubasa", "翼"],

  // Saves: moving one to another device
  "transfer.address": ["Address", "地址"],
  "transfer.addressHint": ["Address (only if not found)", "地址（仅在找不到设备时填写）"],
  "transfer.code": ["Code", "代码"],
  "transfer.enter": ["On the other device, choose {1} and enter {2}", "在另一台设备上选择{1}，然后输入 {2}"],
  "transfer.expired": ["Nothing received it within 5 minutes. Send again to try once more.", "5 分钟内没有设备接收。请重新发送。"],
  "transfer.incoming": ["Incoming", "传入"],
  "transfer.looking": ["Looking for the other device…", "正在寻找另一台设备…"],
  "transfer.manual": ["If it is not found there, enter this address too: {address}", "如果那边找不到本设备，请再输入这个地址：{address}"],
  "transfer.note": ["Send this save to the launcher on another computer or phone, or receive one from it. Both need to be on the same network, such as your home Wi-Fi.", "把这个存档发送到另一台电脑或手机的启动器，或从那里接收存档。两台设备需要在同一网络中，例如家里的 Wi-Fi。"],
  "transfer.outgoing": ["Outgoing", "传出"],
  "transfer.receive": ["Receive…", "接收…"],
  "transfer.receiveNow": ["Receive", "接收"],
  "transfer.received": ["Received.", "已接收。"],
  "transfer.receivedOver": ["Received. Your old save is under Backups.", "已接收。旧存档在“备份”中。"],
  "transfer.refused": ["Stopped after too many wrong codes. Send again for a new one.", "代码输错次数过多，已停止。请重新发送以获取新代码。"],
  "transfer.replace": ["Replace", "替换"],
  "transfer.replaceAsk": ["Replace {name} with the save from the {device}?\n\n{summary}\n\nYour current save is backed up first.", "要用来自“{device}”的存档替换“{name}”吗？\n\n{summary}\n\n会先备份当前存档。"],
  "transfer.send": ["Send…", "发送…"],
  "transfer.sent": ["Sent.", "已发送。"],
  "transfer.stop": ["Stop", "停止"],
  "transfer.title": ["Move to another device", "转移到另一台设备"],
  "transfer.titleReceive": ["Receive save", "接收存档"],
  "transfer.use": ["Use it", "使用"],
  "transfer.useAsk": ["Use the save from the {device} as {name}?\n\n{summary}", "要把来自“{device}”的存档用作“{name}”吗？\n\n{summary}"],

  // Screenshots
  "shots.delete": ["Delete the screenshot {name}?", "要删除截图 {name} 吗？"],
  "shots.deleteTitle": ["Delete screenshot", "删除截图"],
  "shots.keyNote": ["Press F12 in the game to take one.", "在游戏中按 F12 截图。"],
  "shots.kicker": ["V · The picture box", "V · 画匣"],
  "shots.none": ["No screenshots yet.", "还没有截图。"],
  "shots.reveal": ["Show in folder", "在文件夹中显示"],
  "shots.share": ["Share", "分享"],
  "shots.touchNote": ["In the story, tap Screenshot beside the picture to take one.", "阅读剧情时，点击画面旁的“截图”按钮即可截图。"],

  // Mods
  "mods.addFolder": ["Add folder…", "添加文件夹…"],
  "mods.addZip": ["Add .zip…", "添加 .zip…"],
  "mods.added": ["Added {name}.", "已添加 {name}。"],
  "mods.adding": ["Adding…", "正在添加…"],
  "mods.author": ["By {name}", "作者：{name}"],
  "mods.covered": ["Some of its files are replaced by {names}, above it.", "它的部分文件被排在上方的 {names} 替换了。"],
  "mods.down": ["Move down", "下移"],
  "mods.fileMany": ["{count} files", "{count} 个文件"],
  "mods.fileOne": ["1 file", "1 个文件"],
  "mods.kicker": ["VI · The workshop", "VI · 工坊"],
  "mods.none": ["No mods yet. Add one from a folder or a .zip.", "还没有 Mod。可以从文件夹或 .zip 添加。"],
  "mods.nonePhone": ["No mods yet. Add one from a .zip.", "还没有 Mod。可以从 .zip 添加。"],
  "mods.note": ["Mods change the game's pictures, sounds and text. Where two change the same file, the higher one wins. Changes apply the next time you press Play.", "Mod 可以改变游戏的图片、声音和文本。两个 Mod 修改同一个文件时，以排在上方的为准。改动会在下次开始游戏时生效。"],
  "mods.pickFolder": ["Choose the mod's folder", "选择 Mod 的文件夹"],
  "mods.pickZip": ["Choose the mod's .zip", "选择 Mod 的 .zip"],
  "mods.remove": ["Remove", "移除"],
  "mods.removeAsk": ["Remove the mod \"{name}\"? Its files are deleted from the mods folder.", "要移除 Mod“{name}”吗？它的文件会从 Mod 文件夹中删除。"],
  "mods.removeName": ["Remove {name}", "移除 {name}"],
  "mods.removeTitle": ["Remove mod", "移除 Mod"],
  "mods.removed": ["Removed {name}.", "已移除 {name}。"],
  "mods.story": ["Changes the story", "会修改剧情"],
  "mods.storyFor": ["Changes the story · for {names}", "会修改剧情 · 适用于 {names}"],
  "mods.storySkipped": ["Its story changes were made for a script none of your languages has, so the game skips them.", "它的剧情改动所针对的脚本与已安装的语言都不符，游戏会跳过这些改动。"],
  "mods.up": ["Move up", "上移"],
  "mods.use": ["Use {name}", "启用 {name}"],

  // Settings
  "settings.auto": ["Auto (follow system)", "自动（跟随系统）"],
  "settings.crossfade": ["Crossfade between tracks", "曲目间淡入淡出"],
  "settings.data": ["Game data", "游戏数据"],
  "settings.dataFolder": ["Data folder", "数据文件夹"],
  "settings.debug": ["Debug logging", "调试日志"],
  "settings.display": ["Display", "显示"],
  "settings.fadeOut": ["Fade out at the end", "结尾淡出"],
  "settings.followSave": ["Follow my save", "跟随我的存档"],
  "settings.fullscreen": ["Start in fullscreen", "以全屏启动游戏"],
  "settings.graphics": ["Graphics", "图形后端"],
  "settings.graphicsAuto": ["Automatic (Vulkan)", "自动（Vulkan）"],
  "settings.graphicsNote": ["If the game closes on a black screen, switch to OpenGL ES.", "如果游戏黑屏后退出，请切换到 OpenGL ES。"],
  "settings.keepPlaying": ["Keep playing when the game starts", "游戏启动后继续播放"],
  "settings.kicker": ["VII · The study", "VII · 书斋"],
  "settings.language": ["Launcher language", "界面语言"],
  "settings.languageNote": ["For the launcher itself. Pick the game's language on Play.", "仅影响启动器本身。游戏的语言请在“开始”页选择。"],
  "settings.launcher": ["Launcher", "启动器"],
  "settings.loops": ["Times a track loops", "每首曲目的循环次数"],
  "settings.move": ["Move…", "移动…"],
  "settings.movePick": ["Choose an empty folder for the game data", "为游戏数据选择一个空文件夹"],
  "settings.moved": ["Moved.", "已移动。"],
  "settings.moving": ["Moving the game data…", "正在移动游戏数据…"],
  "settings.once": ["Once", "1 次"],
  "settings.runSetup": ["Run setup again", "重新运行设置"],
  "settings.seconds1": ["1 second", "1 秒"],
  "settings.seconds2": ["2 seconds", "2 秒"],
  "settings.seconds3": ["3 seconds", "3 秒"],
  "settings.seconds4": ["4 seconds", "4 秒"],
  "settings.seconds5": ["5 seconds", "5 秒"],
  "settings.seconds8": ["8 seconds", "8 秒"],
  "settings.thrice": ["3 times", "3 次"],
  "settings.titleNote": ["The picture behind the launcher. More appear as your save goes further in the story.", "启动器的背景图。存档的剧情进度越深，可选的图片越多。"],
  "settings.titleNoteEmpty": ["Set up the game to choose the picture behind the launcher.", "完成游戏设置后即可选择启动器的背景图。"],
  "settings.titlePicture": ["Title picture", "标题画面"],
  "settings.titlePictureN": ["Title picture {n}", "标题画面 {n}"],
  "settings.troubleshooting": ["Troubleshooting", "疑难解答"],
  "settings.twice": ["Twice", "2 次"],
  "settings.uninstall": ["Uninstall…", "卸载…"],

  // updating the launcher
  "update.apk": ["Open the APK when it has downloaded.", "下载完成后请打开 APK 安装。"],
  "update.available": ["Version {version} is available.", "有新版本 {version}。"],
  "update.checkFailed": ["Could not check for updates.\n{error}", "无法检查更新。\n{error}"],
  "update.downloading": ["Downloading…", "正在下载…"],
  "update.failed": ["The update failed: {error}", "更新失败：{error}"],
  "update.installing": ["Installing… the launcher restarts by itself.", "正在安装… 启动器会自动重启。"],
  "update.kicker": ["Update available", "有可用更新"],
  "update.later": ["Later", "稍后"],
  "update.latest": ["You have the latest version.", "已是最新版本。"],
  "update.managed": ["RecompLauncher keeps Open Catbox up to date.", "Open Catbox 由 RecompLauncher 负责更新。"],
  "update.now": ["Update now", "立即更新"],
  "update.percent": ["Downloading… {percent}", "正在下载… {percent}"],
  "update.unfinished": ["The update did not finish", "更新未完成"],

  // Version history (the notes themselves are the changelog's, in English)
  "history.installed": ["Installed", "已安装"],
  "history.kicker": ["VIII · The chronicle", "VIII · 编年史"],
  "history.offline": ["Could not check for newer releases.", "无法检查是否有更新的版本。"],

  // About
  "about.also": ["Also used", "其他组件"],
  "about.alsoText": ["Tauri · SDL3 · winit · Recomp Achievements · hactool and LibHac · the Cinzel, Cormorant Garamond and Shippori Mincho B1 typefaces (SIL Open Font Licence).", "Tauri · SDL3 · winit · Recomp Achievements · hactool 与 LibHac · Cinzel、Cormorant Garamond 和 Shippori Mincho B1 字体（SIL 开放字体许可证）。"],
  "about.by": ["Created by {1}.", "由 {1} 创作。"],
  "about.chinese": ["{1} by SNSTeam ({2}).", "{1}：由日不落汉化组（SNSTeam）制作（{2}）。"],
  "about.chineseName": ["Simplified Chinese", "简体中文"],
  "about.contact": ["These were made for the Switch release, not for Open Catbox. Please don't contact their authors for help with Open Catbox.", "这些翻译都是为 Switch 版制作的，并非为 Open Catbox 制作。请不要就 Open Catbox 的问题联系其作者。"],
  "about.english": ["{1} by &Olga and its contributors ({2}).", "{1}：由 &Olga 及贡献者制作（{2}）。"],
  "about.game": ["The game", "游戏"],
  "about.gameText": ["{1} was created by Ryukishi07 and 07th Expansion. The Switch release {2} is published by Entergram. {3}", "{1}由龙骑士07 与 07th Expansion 创作，Switch 版{2}由 Entergram 发行。{3}"],
  "about.kicker": ["IX · The authors", "IX · 作者们"],
  "about.noticeError": ["The licence texts could not be loaded: {error}", "无法加载许可证文本：{error}"],
  "about.notices": ["Third-party licences", "第三方许可证"],
  "about.own": ["You need to own the game.", "你需要拥有正版游戏。"],
  "about.port": ["{1} is a free PC port of {2}, under the Mozilla Public License 2.0. {3}", "{1} 是{2}的免费 PC 移植版，以 Mozilla Public License 2.0 许可证发布。{3}"],
  "about.repository": ["repository", "仓库"],
  "about.saku": ["Saku", "《咲》"],
  "about.shin": ["It is built on {1} by DCNick3 and its contributors.", "它基于 DCNick3 及贡献者开发的 {1}。"],
  "about.source": ["Source code", "源代码"],
  "about.translations": ["Translations", "翻译"],
  "about.umineko": ["Umineko no Naku Koro ni", "《海猫鸣泣之时》"],
  "about.uminekoSaku": ["Umineko no Naku Koro ni Saku", "《海猫鸣泣之时咲》"],
  "about.website": ["website", "官网"],
  "about.x": ["{1} by Foxdear ({2}).", "{1}：由 Foxdear 制作（{2}）。"],
};

// What the Rust side says (steps, warnings, errors), as its sources have it: [English, Simplified Chinese], tried in
// this order. A {hole} holds whatever is there. Those in OWN_WORDS hold more of what the Rust side says, translated in
// turn; the others a name, a path or a number, which may read like a message but is the player's and shows as it is.
// What is not listed (the system's and the libraries' errors, mostly) shows as it came.
const OWN_WORDS = ["error", "step", "what"];
const FROM_RUST = [
  // steps
  ["{step} ({done} of {size})", "{step}（{done} / {size}）"],
  ["Downloading", "正在下载"],
  ["Installing", "正在安装"],
  ["Reading the base game", "正在读取游戏本体"],
  ["Reading the update", "正在读取更新"],
  ["Extracting data.rom", "正在提取 data.rom"],
  ["Extracting the update's main", "正在提取更新的 main"],
  ["Extracting the 1.0.3 script", "正在提取 1.0.3 脚本"],
  ["Checking data.rom", "正在检查 data.rom"],
  ["Copying the game data", "正在复制游戏数据"],
  ["Moving the game data", "正在移动游戏数据"],
  ["Copying the launcher and the game engine", "正在复制启动器和游戏引擎"],
  ["Creating shortcuts", "正在创建快捷方式"],
  ["Adding Open Catbox to Installed apps", "正在将 Open Catbox 添加到“已安装的应用”"],
  ["Installed", "已安装"],

  // setting the game up
  ["The {what} was not found: {path}", "找不到{what}：{path}"],
  ["game file", "游戏文件"],
  ["update file", "更新文件"],
  ["This file is not a Switch game dump (.nsp, .xci or .nup).", "这个文件不是 Switch 游戏转储（.nsp、.xci 或 .nup）。"],
  ["Compressed dumps (.nsz, .xcz) aren't supported. Decompress it first.", "不支持压缩的转储（.nsz、.xcz）。请先解压。"],
  ["This is a different game ({id}), not Umineko no Naku Koro ni Saku ({expected}).", "这是另一款游戏（{id}），不是《海猫鸣泣之时咲》（{expected}）。"],
  ["This is the 1.0.3 update. Please choose the base game here.", "这是 1.0.3 更新。请在这里选择游戏本体。"],
  ["This is the base game. Please choose the 1.0.3 update here.", "这是游戏本体。请在这里选择 1.0.3 更新。"],
  ["This file contains no game program.", "这个文件里没有游戏程序。"],
  ["The base game has no data.rom. Is this really Umineko no Naku Koro ni Saku?", "游戏本体里没有 data.rom。这真的是《海猫鸣泣之时咲》吗？"],
  ["The game file is damaged: its {name} doesn't match its checksum. Copy it again.", "游戏文件已损坏：其中的 {name} 与校验值不符。请重新复制。"],
  ["prod.keys is needed for an .nsp or .xci file.", ".nsp 或 .xci 文件需要 prod.keys。"],
  ["This prod.keys has no header_key. Please choose the prod.keys dumped from your Switch (e.g. with Lockpick_RCM).", "这个 prod.keys 里没有 header_key。请选择从你的 Switch 导出的 prod.keys（例如用 Lockpick_RCM 导出）。"],
  ["prod.keys has no {name}. Dump prod.keys again from a console whose firmware is at least as new as the game.", "prod.keys 里没有 {name}。请用固件版本不低于游戏要求的主机重新导出 prod.keys。"],
  ["The NCA header could not be decrypted. Is header_key in prod.keys correct?", "无法解密 NCA 文件头。prod.keys 中的 header_key 是否正确？"],
  ["The dump's ticket could not be read.", "无法读取转储中的票据。"],
  ["This dump has a personalised ticket. Please also choose the title.keys dumped from your console.", "这份转储使用个人化票据。请同时选择从你的主机导出的 title.keys。"],
  ["This dump has no usable ticket. Please also choose the title.keys dumped from your console.", "这份转储没有可用的票据。请同时选择从你的主机导出的 title.keys。"],
  ["This .nup can't be read: {error}.", "无法读取这个 .nup：{error}。"],
  ["This .nup has no base game. Choose one that holds the base game.", "这个 .nup 里没有游戏本体。请选择包含游戏本体的 .nup。"],
  ["An update .nsp can't be added to a .nup. Choose a .nup that holds the update.", "更新 .nsp 不能与 .nup 一起使用。请选择包含更新的 .nup。"],
  ["data.rom does not match the known 1.0.0 dump (SHA-256 {hash}). The game may still run, but this dump is untested.", "data.rom 与已知的 1.0.0 转储不符（SHA-256 {hash}）。游戏也许仍能运行，但这份转储未经测试。"],
  ["The update's main is not the known 1.0.3 build. Japanese may not work.", "更新的 main 不是已知的 1.0.3 版本。日语可能无法使用。"],
  ["The update's patch.rom is not the known 1.0.3 one. Japanese may not work.", "更新的 patch.rom 不是已知的 1.0.3 版本。日语可能无法使用。"],
  ["Not enough free space in {path}: setup needs about {needed} GB, {free} GB are free.", "{path} 的可用空间不足：设置需要约 {needed} GB，目前可用 {free} GB。"],
  ["Cannot create the data folder {path}: {error}", "无法创建数据文件夹 {path}：{error}"],

  // the game data's folder
  ["This folder has no data.rom.", "这个文件夹里没有 data.rom。"],
  ["Choose an empty folder.", "请选择空文件夹。"],
  ["Choose a folder outside the game data.", "请选择游戏数据之外的文件夹。"],
  ["RecompLauncher keeps the game data in its own folder.", "RecompLauncher 将游戏数据保存在它自己的文件夹里。"],
  ["The game data was not moved. {error}", "游戏数据未移动。{error}"],
  ["Not enough free space (needs {size}).", "可用空间不足（需要 {size}）。"],
  ["Your game data was moved here.", "你的游戏数据已搬到这里。"],
  ["Your game data stays in {path}. {error}", "你的游戏数据仍保留在 {path}。{error}"],
  ["Your game data stays in {path}.", "你的游戏数据仍保留在 {path}。"],
  ["Your saves were copied here. The originals stay in {path}.", "你的存档已复制到这里。原存档仍保留在 {path}。"],
  ["Cannot copy your saves: {error}", "无法复制你的存档：{error}"],
  ["The game data is not set up.", "尚未设置游戏数据。"],
  ["{file} is not in the game data.", "游戏数据中没有 {file}。"],

  // starting the game
  ["Game data missing. Run setup again.", "缺少游戏数据。请重新运行设置。"],
  ["This language is not installed yet.", "尚未安装此语言。"],
  ["The game is already running.", "游戏已在运行。"],
  ["The game (shin) was not found next to the launcher.", "在启动器旁找不到游戏程序（shin）。"],
  ["Cannot start the game: {error}", "无法启动游戏：{error}"],
  ["Close the game first.", "请先关闭游戏。"],
  ["This save was last played with other story mods, so its bookmarks may open in the wrong place. Play anyway? A new save avoids this.", "这个存档上次游玩时使用了不同的剧情 Mod，其中的书签可能会跳到错误的位置。仍要开始吗？新建一个存档可以避免这个问题。"],

  // languages
  ["Cannot reach GitHub: {error}", "无法连接 GitHub：{error}"],
  ["Missing release download URL.", "缺少版本下载链接。"],
  ["Cannot reach SNSTeam's patch on MEGA. Try again or install from a ZIP.", "无法从 MEGA 获取日不落汉化组的补丁。请重试或从 ZIP 安装。"],
  ["The Chinese patch download is incomplete or damaged. Try again.", "汉化补丁下载不完整或已损坏，请重试。"],
  ["The latest release of {repo} has no {file}.", "{repo} 的最新版本中没有 {file}。"],
  ["Download failed: {error}", "下载失败：{error}"],
  ["Download interrupted: {error}", "下载中断：{error}"],
  ["Download incomplete ({done} of {size} bytes).", "下载不完整（{done} / {size} 字节）。"],
  ["This is not a valid zip: {error}", "这不是有效的 zip 文件：{error}"],
  ["The archive does not have the expected layout (romfs/patch.rom and exefs/main).", "压缩包的结构不符合要求（需要 romfs/patch.rom 和 exefs/main）。"],
  ["Multiple patches found. Choose a zip with one patch.", "找到了多个补丁。请选择只包含一个补丁的 zip 文件。"],
  ["The unpacked patch exceeds 2 GiB.", "解压后的补丁超过 2 GiB。"],
  ["The patch exceeds its size limit.", "补丁超过了大小限制。"],
  ["Multiple patches found. Choose the top-level folder of a single unpacked patch.", "找到了多个补丁。请选择单个补丁解压后的顶层文件夹。"],
  ["Missing romfs/patch.rom or exefs/main. Choose the top-level folder of the unpacked patch.", "缺少 romfs/patch.rom 或 exefs/main。请选择补丁解压后的顶层文件夹。"],
  ["Missing the system text patch. Choose the top-level folder containing both contents and exefs_patches, or the original .zip.", "缺少系统文本补丁。请选择同时包含 contents 和 exefs_patches 的顶层文件夹，或原始 .zip。"],
  ["The IPS does not match exefs/main.", "IPS 与 exefs/main 不匹配。"],
  ["Its patch.rom is not a game archive (ROM2).", "其中的 patch.rom 不是游戏档案（ROM2）。"],
  ["Its exefs/main is not the game's executable (NSO).", "其中的 exefs/main 不是游戏的可执行文件（NSO）。"],
  ["Cannot read the build ID of exefs/main: {error}", "无法读取 exefs/main 的 build ID：{error}"],
  ["Cannot replace the old version (is the game running?): {error}", "无法替换旧版本（游戏是否正在运行？）：{error}"],

  // saves
  ["This save is gone.", "这个存档已不存在。"],
  ["This backup is gone.", "这个备份已不存在。"],
  ["This save cannot be read.", "无法读取这个存档。"],
  ["This is not a save file the game can read.", "这不是游戏能读取的存档文件。"],
  ["A save with this name already exists.", "已有同名的存档。"],
  ["Use a name of up to 40 letters, without / \\ : * ? \" < > |.", "名称最多 40 个字符，且不能包含 / \\ : * ? \" < > |。"],
  ["Cannot back up your save: {error}", "无法备份你的存档：{error}"],
  ["Cannot write your save: {error}", "无法写入你的存档：{error}"],
  ["Cannot export the save: {error}", "无法导出存档：{error}"],
  ["Cannot rename the save: {error}", "无法重命名存档：{error}"],
  ["Cannot delete the save: {error}", "无法删除存档：{error}"],
  ["Cannot delete the backup: {error}", "无法删除备份：{error}"],

  // moving a save to another device
  ["Windows PC", "Windows 电脑"],
  ["Linux PC", "Linux 电脑"],
  ["Android device", "Android 设备"],
  ["iPhone or iPad", "iPhone 或 iPad"],
  ["other device", "其他设备"],
  ["There is no save to send yet.", "还没有可以发送的存档。"],
  ["Cannot start sending: {error}", "无法开始发送：{error}"],
  ["The code has 6 digits.", "代码是 6 位数字。"],
  ["The code is wrong, or that device stopped sending.", "代码错误，或者那台设备已停止发送。"],
  ["Enter the address as the other device shows it, with the number after the colon.", "请按另一台设备显示的内容输入地址，包括冒号后的数字。"],
  ["No device is sending here. Check both are on the same network, or enter the address the other device shows.", "没有找到正在发送的设备。请确认两台设备在同一网络中，或输入另一台设备显示的地址。"],
  ["The other device cannot be reached. Check it is still sending.", "无法连接另一台设备。请确认它仍在发送。"],
  ["That device sent something else than a save.", "那台设备发送的不是存档。"],
  ["That is not a save the game can read.", "这不是游戏能读取的存档。"],
  ["Receive the save again.", "请重新接收存档。"],

  // screenshots and mods
  ["This screenshot is gone.", "这张截图已不存在。"],
  ["This mod is already in the mods folder.", "这个 Mod 已经在 Mod 文件夹里了。"],
  ["Choose the mod's own folder.", "请选择 Mod 自己的文件夹。"],
  ["A mod named \"{name}\" is already installed. Remove it first.", "已安装名为“{name}”的 Mod。请先将其移除。"],
  ["This mod has no files.", "这个 Mod 没有任何文件。"],
  ["This mod is not installed.", "这个 Mod 没有安装。"],
  ["Not a valid zip: {error}", "不是有效的 zip 文件：{error}"],
  ["The archive has an unsafe path: {path}", "压缩包中有不安全的路径：{path}"],
  ["Cannot delete the mod: {error}", "无法删除 Mod：{error}"],

  // any file, after the particular ones above
  ["The copy failed: {error}", "复制失败：{error}"],
  ["{path} differs from the original", "{path} 与原文件不一致"],
  ["Cannot replace {path}: {error}. Close Open Catbox and the game, then try again.", "无法替换 {path}：{error}。请关闭 Open Catbox 和游戏后重试。"],
  ["Cannot create the shortcut: {error}", "无法创建快捷方式：{error}"],
  ["Cannot save the update: {error}", "无法保存更新：{error}"],
  ["Cannot create {path}: {error}", "无法创建 {path}：{error}"],
  ["Cannot open {path}: {error}", "无法打开 {path}：{error}"],
  ["Cannot read {path}: {error}", "无法读取 {path}：{error}"],
  ["Cannot write {path}: {error}", "无法写入 {path}：{error}"],
  ["Cannot copy {path}: {error}", "无法复制 {path}：{error}"],
  ["Cannot unpack {path}: {error}", "无法解压 {path}：{error}"],
  ["{step} failed: {error}", "“{step}”时失败：{error}"],
];

let uiLanguage = null; // "en" or "zh", once setLanguage has run

/** The first of the system's languages the launcher has, else English. Any Chinese counts, Traditional too: Simplified
 * is the only Chinese here, and Settings has English for those who prefer it. */
function systemLanguage(languages = navigator.languages?.length ? navigator.languages : [navigator.language]) {
  const ids = languages.map((tag) => String(tag).toLowerCase().split("-")[0]);
  return ids.find((id) => UI_LANGUAGES.includes(id)) ?? "en";
}

/** Shows the page in `picked` ("en" or "zh"), or in the system's language for anything else. True when that changed it:
 * the lists the scripts draw are then theirs to draw again. */
function setLanguage(picked) {
  const language = UI_LANGUAGES.includes(picked) ? picked : systemLanguage();
  if (language === uiLanguage) return false;
  uiLanguage = language;
  document.documentElement.lang = HTML_LANG[language];
  applyI18n();
  return true;
}

/** The text `key` in the launcher's language (else in English, else the key as it is), each {name} filled in from
 * `vars`: a value, or a function that gives it */
function t(key, vars = {}) {
  const texts = TEXTS[key];
  const text = texts?.[UI_LANGUAGES.indexOf(uiLanguage)] ?? texts?.[0] ?? key;
  return text.replace(/\{(\w+)\}/g, (hole, name) => {
    const value = vars[name];
    return value === undefined ? hole : typeof value === "function" ? value() : value;
  });
}

const rustTexts = FROM_RUST.map(([english, chinese]) => {
  const pattern = english.replace(/[.*+?^$()|[\]\\]/g, "\\$&").replace(/\{(\w+)\}/g, "(?<$1>.+?)");
  return [new RegExp(`^${pattern}$`, "s"), chinese];
});
function fromRust(text) {
  for (const [pattern, chinese] of rustTexts) {
    const holes = pattern.exec(text);
    if (!holes) continue;
    return chinese.replace(/\{(\w+)\}/g, (_, name) => {
      const held = holes.groups[name];
      return (OWN_WORDS.includes(name) && fromRust(held)) || held;
    });
  }
  return null;
}

/** What the Rust side said, in the launcher's language. An unknown one shows as it came; an unknown error, after a few
 * words that say it is one. */
function said(text, kind = "") {
  const message = String(text);
  if (uiLanguage === "en" || !message) return message;
  return fromRust(message) ?? (kind === "error" ? t("common.error", { error: message }) : message);
}

// the elements whose text a script set, each with the function that gives it
const scriptTexts = new WeakMap();
/** Puts what `text()` gives in `el`, now and whenever the language changes */
function setText(el, text) {
  scriptTexts.set(el, text);
  el.dataset.i18n = "";
  el.textContent = text();
}

// the child elements of a data-i18n-html element, as index.html has them
const ownChildren = new WeakMap();
/** Writes `text` around the element's own children, {1} being the first: they are moved, not made again, and no HTML
 * is read from the text */
function fillAround(el, text) {
  if (!ownChildren.has(el)) ownChildren.set(el, [...el.children]);
  const children = ownChildren.get(el);
  el.replaceChildren(...text.split(/(\{\d+\})/).map((part) => children[/^\{(\d+)\}$/.exec(part)?.[1] - 1] ?? part));
}

/** Writes the texts of everything under `root` marked with data-i18n (its text), data-i18n-html (its text, around its
 * child elements), data-i18n-title, data-i18n-placeholder or data-i18n-aria. A key without an entry leaves the page's
 * English. */
function applyI18n(root = document) {
  const each = (name, write) => {
    for (const el of root.querySelectorAll(`[data-i18n${name}]`)) {
      const key = el.getAttribute(`data-i18n${name}`);
      if (key in TEXTS) write(el, t(key));
    }
  };
  each("", (el, text) => (el.textContent = text));
  each("-html", fillAround);
  each("-title", (el, text) => (el.title = text));
  each("-placeholder", (el, text) => (el.placeholder = text));
  each("-aria", (el, text) => el.setAttribute("aria-label", text));
  for (const el of root.querySelectorAll('[data-i18n=""]')) el.textContent = scriptTexts.get(el)();
}

// the system's language at once; app.js sets the picked one when the settings arrive, before any screen shows
setLanguage(null);
