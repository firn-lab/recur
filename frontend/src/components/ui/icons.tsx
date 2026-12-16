import { forwardRef } from "react";
import {
  HugeiconsIcon,
  type HugeiconsIconProps,
  type IconSvgElement,
} from "@hugeicons/react";
import * as h from "@hugeicons/core-free-icons";

export type Icon = ReturnType<typeof make>;

function make(icon: IconSvgElement) {
  return forwardRef<SVGSVGElement, Omit<HugeiconsIconProps, "icon">>(
    function Icon(props, ref) {
      return <HugeiconsIcon ref={ref} icon={icon} strokeWidth={2} {...props} />;
    },
  );
}

export const AlertCircle = make(h.AlertCircleIcon);
export const AlertTriangle = make(h.Alert02Icon);
export const TriangleAlertIcon = AlertTriangle;
export const Archive = make(h.Archive02Icon);
export const ArchiveIcon = Archive;
export const ArchiveRestoreIcon = make(h.Unarchive03Icon);
export const ArrowLeft = make(h.ArrowLeft02Icon);
export const ArrowRight = make(h.ArrowRight02Icon);
export const ArrowUpDown = make(h.ArrowUpDownIcon);
export const Calendar = make(h.Calendar03Icon);
export const CalendarIcon = Calendar;
export const CalendarDays = Calendar;
export const Check = make(h.Tick02Icon);
export const CheckIcon = Check;
export const CheckSquareIcon = make(h.CheckmarkSquare02Icon);
export const SquareCheck = CheckSquareIcon;
export const Square = make(h.SquareIcon);
export const ChevronDownIcon = make(h.ArrowDown01Icon);
export const ChevronUpIcon = make(h.ArrowUp01Icon);
export const ChevronLeft = make(h.ArrowLeft01Icon);
export const ChevronLeftIcon = ChevronLeft;
export const ChevronRight = make(h.ArrowRight01Icon);
export const ChevronRightIcon = ChevronRight;
export const CircleCheckIcon = make(h.CheckmarkCircle02Icon);
export const Download = make(h.Download01Icon);
export const ExternalLink = make(h.LinkSquare02Icon);
export const Eye = make(h.ViewIcon);
export const EyeOff = make(h.ViewOffIcon);
export const FilePlus2 = make(h.FileAddIcon);
export const FileQuestion = make(h.FileUnknownIcon);
export const Heart = make(h.FavouriteIcon);
export const History = make(h.TransactionHistoryIcon);
export const Home = make(h.Home01Icon);
export const InfoIcon = make(h.InformationCircleIcon);
export const LinkIcon = make(h.Link01Icon);
export const Loader2 = make(h.Loading03Icon);
export const Loader2Icon = Loader2;
export const LogOut = make(h.Logout01Icon);
export const Menu = make(h.Menu01Icon);
export const Moon = make(h.Moon02Icon);
export const MoreVertical = make(h.MoreVerticalIcon);
export const OctagonXIcon = make(h.CancelCircleIcon);
export const Palette = make(h.PaintBoardIcon);
export const PanelLeftIcon = make(h.SidebarLeftIcon);
export const Plus = make(h.Add01Icon);
export const PlusIcon = Plus;
export const RotateCcw = make(h.ArrowReloadHorizontalIcon);
export const Scale = make(h.JusticeScale01Icon);
export const ServerCrash = make(h.ServerStack01Icon);
export const Settings = make(h.Settings01Icon);
export const ShieldAlert = make(h.SecurityWarningIcon);
export const ShieldIcon = make(h.Shield01Icon);
export const SlidersHorizontal = make(h.SlidersHorizontalIcon);
export const Sun = make(h.Sun03Icon);
export const TerminalIcon = make(h.CommandLineIcon);
export const Trash2Icon = make(h.Delete02Icon);
export const TrashIcon = Trash2Icon;
export const Upload = make(h.Upload04Icon);
export const User = make(h.UserIcon);
export const Camera = make(h.Camera01Icon);
export const Bell = make(h.Notification03Icon);
export const UserX = make(h.UserRemove01Icon);
export const Users = make(h.UserMultipleIcon);
export const UsersIcon = Users;
export const WifiOff = make(h.WifiDisconnected01Icon);
export const X = make(h.Cancel01Icon);
export const XIcon = X;
