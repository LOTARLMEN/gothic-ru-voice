META
{
  Parser = Menu;
  After = zUnionMenu.d;
  Namespace = NaturalReader;
};
// Union menu script: UTF-8 WITHOUT BOM.
func string Ru(var string value)
{
  return Str_GetLocalizedString(value, value, value, value);
};
const int Start_PY = 1400;
const int Menu_DY = 650;
var int CurrentRow;
const string MenuBackPic = "UnionMenu_BackPic.tga";
const string ItemBackPic = "";
const string ChoiceBackPic = "MENU_CHOICE_BACK.TGA";
const string FontSmall = "font_old_10_white.tga";
const string FontBig = "font_old_20_white.tga";

func void InitStyle()
{
  MenuBackPic = MENU_BACK_PIC;
  ItemBackPic = MENU_ITEM_BACK_PIC;
  ChoiceBackPic = MENU_CHOICE_BACK_PIC;
  FontSmall = MENU_FONT_SMALL;
  FontBig = MENU_FONT_DEFAULT;
};

prototype C_READER_MENU(C_MENU)
{
  InitStyle();
  C_MENU_DEF();
  backpic = MenuBackPic;
  items[0] = "";
  items[100] = "Union_menuitem_back";
  flags = flags | MENU_SHOW_INFO;
};

instance ReaderLabel(C_MENU_ITEM_DEF)
{
  backpic = ItemBackPic;
  posx = 400;
  posy = Start_PY + Menu_DY * CurrentRow + 120;
  dimx = 8000;
  dimy = 750;
  fontname = FontSmall;
  flags = flags | IT_EFFECTS_NEXT;
  onselaction[0] = SEL_ACTION_UNDEF;
};

instance ReaderChoice(C_MENU_ITEM_DEF)
{
  backpic = ChoiceBackPic;
  type = MENU_ITEM_CHOICEBOX;
  fontname = FontSmall;
  posx = 6000;
  posy = Start_PY + Menu_DY * CurrentRow + 120;
  dimx = 2000;
  dimy = 350;
  flags = flags & ~IT_SELECTABLE;
  flags = flags | IT_TXT_CENTER;
  onchgsetoptionsection = "NATURALREADER";
};

instance MenuItem_Union_Auto_NaturalReader(C_MENU_ITEM_UNION_DEF)
{
  text[0] = Ru("Чтение вслух");
  text[1] = Ru("Откройте книгу или записку и нажмите R для чтения вслух.");
  onselaction[0] = SEL_ACTION_STARTMENU;
  onselaction_s[0] = "NaturalReader:Menu_Opt_Reader";
};

instance Menu_Opt_Reader(C_READER_MENU)
{
  Menu_SearchItems("NaturalReader:MENUITEM_OPT_READER_*");
};

instance MenuItem_Opt_Reader_Headline(C_MENU_ITEM_DEF)
{
  type = MENU_ITEM_TEXT;
  posx = 0;
  posy = 450;
  dimx = 8100;
  fontname = FontBig;
  flags = flags & ~IT_SELECTABLE;
  flags = flags | IT_TXT_CENTER;
  text[0] = Ru("ЧТЕНИЕ ВСЛУХ");
};

instance MenuItem_Opt_Reader_Enabled(C_MENU_ITEM)
{
  CurrentRow = 1;
  ReaderLabel();
  text[0] = Ru("Включить озвучку");
  text[1] = Ru("Нажмите R, чтобы начать или остановить чтение.");
};
instance MenuItem_Opt_Reader_Enabled_Choice(C_MENU_ITEM_DEF)
{
  ReaderChoice();
  onchgsetoption = "Enabled";
  text[0] = Ru("Выкл.|Вкл.");
};

instance MenuItem_Opt_Reader_Voice(C_MENU_ITEM)
{
  CurrentRow = 2;
  ReaderLabel();
  text[0] = Ru("Голос рассказчика");
  text[1] = Ru("Выберите голос для чтения книг и записок.");
};
instance MenuItem_Opt_Reader_Voice_Choice(C_MENU_ITEM_DEF)
{
  ReaderChoice();
  onchgsetoption = "Voice";
  text[0] = Ru("Дмитрий|Андриан|Светлана|Дарья|Айдар|Евгений");
};

instance MenuItem_Opt_Reader_Rate(C_MENU_ITEM)
{
  CurrentRow = 3;
  ReaderLabel();
  text[0] = Ru("Скорость чтения");
  text[1] = Ru("Выберите +1 или +2, чтобы немного ускорить речь.");
};
instance MenuItem_Opt_Reader_Rate_Choice(C_MENU_ITEM_DEF)
{
  ReaderChoice();
  onchgsetoption = "Rate";
  text[0] = Ru("-10|-9|-8|-7|-6|-5|-4|-3|-2|-1|Обычная|+1|+2|+3|+4|+5|+6|+7|+8|+9|+10");
};

instance MenuItem_Opt_Reader_Volume(C_MENU_ITEM)
{
  CurrentRow = 4;
  ReaderLabel();
  text[0] = Ru("Громкость рассказчика");
  text[1] = Ru("Измените громкость, чтобы услышать пример.");
};
instance MenuItem_Opt_Reader_Volume_Choice(C_MENU_ITEM_DEF)
{
  ReaderChoice();
  onchgsetoption = "Volume";
  text[0] = Ru("0%|10%|20%|30%|40%|50%|60%|70%|80%|90%|100%");
};

instance MenuItem_Opt_Reader_Background(C_MENU_ITEM)
{
  CurrentRow = 5;
  ReaderLabel();
  text[0] = Ru("Фоновое чтение");
  text[1] = Ru("Продолжать чтение после закрытия книги. R останавливает голос.");
};
instance MenuItem_Opt_Reader_Background_Choice(C_MENU_ITEM_DEF)
{
  ReaderChoice();
  onchgsetoption = "Background";
  text[0] = Ru("Выкл.|Вкл.");
};

instance MenuItem_Opt_Reader_Hint(C_MENU_ITEM_DEF)
{
  type = MENU_ITEM_TEXT;
  posx = 0;
  posy = 5900;
  dimx = 8100;
  fontname = FontSmall;
  flags = flags & ~IT_SELECTABLE;
  flags = flags | IT_TXT_CENTER;
  text[0] = Ru("R  -  начать или остановить чтение");
};
