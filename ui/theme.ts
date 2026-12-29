import { selectTheme } from "shadcn-nsh/theme";
import { nativeTheme } from "shadcn-nsh/themes/native";

// Install once per UI runtime, before mounting. Appearance changes only the color scheme.
selectTheme(nativeTheme());
