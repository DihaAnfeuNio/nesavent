import type { Icon, IconProps, IconWeight } from '@phosphor-icons/react';
import {
    ArrowCounterClockwiseIcon,
    ArrowLeftIcon,
    ArrowRightIcon,
    ArrowSquareOutIcon,
    ArrowsClockwiseIcon,
    ArrowsLeftRightIcon,
    ArrowsOutSimpleIcon,
    BellRingingIcon,
    BookmarkSimpleIcon,
    BuildingsIcon,
    CalendarCheckIcon,
    CalendarDotsIcon,
    CalendarIcon,
    CalendarPlusIcon,
    CameraIcon,
    CameraSlashIcon,
    CaretDownIcon,
    CaretLeftIcon,
    CaretRightIcon,
    CertificateIcon,
    ChartBarIcon,
    CheckCircleIcon,
    CheckIcon,
    ClockCountdownIcon,
    ClockCounterClockwiseIcon,
    ClockIcon,
    CloudSlashIcon,
    CompassIcon,
    CreditCardIcon,
    DownloadSimpleIcon,
    EnvelopeOpenIcon,
    EnvelopeSimpleIcon,
    EyeIcon,
    FadersHorizontalIcon,
    FileTextIcon,
    FloppyDiskIcon,
    GameControllerIcon,
    GraduationCapIcon,
    ImageSquareIcon,
    InfoIcon,
    KeyboardIcon,
    ListIcon,
    LockSimpleIcon,
    MagnifyingGlassIcon,
    MapPinIcon,
    MegaphoneIcon,
    MinusIcon,
    MoneyIcon,
    MusicNotesIcon,
    NotePencilIcon,
    PaletteIcon,
    PaperPlaneTiltIcon,
    PencilSimpleIcon,
    PencilSimpleLineIcon,
    PlusIcon,
    PresentationChartIcon,
    ProhibitIcon,
    QrCodeIcon,
    QuestionIcon,
    ReceiptIcon,
    RocketLaunchIcon,
    ShareNetworkIcon,
    ShieldCheckIcon,
    ShieldIcon,
    ShieldWarningIcon,
    SlidersHorizontalIcon,
    SquaresFourIcon,
    StarIcon,
    TagIcon,
    TicketIcon,
    TrashIcon,
    TrendUpIcon,
    TrophyIcon,
    UserIcon,
    UserPlusIcon,
    UsersThreeIcon,
    WarningCircleIcon,
    WarningIcon,
    WifiHighIcon,
    WifiSlashIcon,
    XCircleIcon,
    XIcon,
} from '@phosphor-icons/react/ssr';
import type { ReactElement } from 'react';

export type NesaventIconProps = IconProps & {
    'data-icon'?: string;
};

export type NesaventIcon = (props: NesaventIconProps) => ReactElement;

function createIcon(
    IconComponent: Icon,
    defaultWeight: IconWeight = 'duotone',
    supportFillClass = false,
): NesaventIcon {
    function CustomIcon({ weight, className, ...props }: NesaventIconProps): ReactElement {
        const resolvedWeight =
            weight ?? (supportFillClass && className?.includes('fill-current') ? 'fill' : defaultWeight);
        return <IconComponent weight={resolvedWeight} className={className} {...props} />;
    }

    CustomIcon.displayName = IconComponent.displayName ?? 'NesaventIcon';
    return CustomIcon;
}

// Expressive duotone icons for categories, badges, cards, status, and campus domains
export const AlertCircle = createIcon(WarningCircleIcon, 'duotone');
export const AlertTriangle = createIcon(WarningIcon, 'duotone');
export const Award = createIcon(CertificateIcon, 'duotone');
export const Ban = createIcon(ProhibitIcon, 'duotone');
export const Banknote = createIcon(MoneyIcon, 'duotone');
export const BarChart3 = createIcon(ChartBarIcon, 'duotone');
export const BellRing = createIcon(BellRingingIcon, 'duotone');
export const Bookmark = createIcon(BookmarkSimpleIcon, 'duotone', true);
export const Building2 = createIcon(BuildingsIcon, 'duotone');
export const CalendarCheck2 = createIcon(CalendarCheckIcon, 'duotone');
export const CalendarClock = createIcon(ClockCountdownIcon, 'duotone');
export const CalendarDays = createIcon(CalendarDotsIcon, 'duotone');
export const CalendarPlus = createIcon(CalendarPlusIcon, 'duotone');
export const CalendarSearch = createIcon(CalendarIcon, 'duotone');
export const Camera = createIcon(CameraIcon, 'duotone');
export const CameraOff = createIcon(CameraSlashIcon, 'duotone');
export const CheckCircle2 = createIcon(CheckCircleIcon, 'duotone');
export const Clock = createIcon(ClockIcon, 'duotone');
export const CloudOff = createIcon(CloudSlashIcon, 'duotone');
export const Compass = createIcon(CompassIcon, 'duotone');
export const CreditCard = createIcon(CreditCardIcon, 'duotone');
export const Download = createIcon(DownloadSimpleIcon, 'duotone');
export const Edit3 = createIcon(PencilSimpleLineIcon, 'duotone');
export const Eye = createIcon(EyeIcon, 'duotone');
export const FileEdit = createIcon(NotePencilIcon, 'duotone');
export const FileQuestion = createIcon(QuestionIcon, 'duotone');
export const FileText = createIcon(FileTextIcon, 'duotone');
export const Gamepad2 = createIcon(GameControllerIcon, 'duotone');
export const GraduationCap = createIcon(GraduationCapIcon, 'duotone');
export const HelpCircle = createIcon(QuestionIcon, 'duotone');
export const History = createIcon(ClockCounterClockwiseIcon, 'duotone');
export const ImagePlus = createIcon(ImageSquareIcon, 'duotone');
export const Info = createIcon(InfoIcon, 'duotone');
export const Keyboard = createIcon(KeyboardIcon, 'duotone');
export const LayoutDashboard = createIcon(SquaresFourIcon, 'duotone');
export const Lock = createIcon(LockSimpleIcon, 'duotone');
export const Mail = createIcon(EnvelopeSimpleIcon, 'duotone');
export const MailCheck = createIcon(EnvelopeOpenIcon, 'duotone');
export const MapPin = createIcon(MapPinIcon, 'duotone');
export const Megaphone = createIcon(MegaphoneIcon, 'duotone');
export const Music = createIcon(MusicNotesIcon, 'duotone');
export const Palette = createIcon(PaletteIcon, 'duotone');
export const Pencil = createIcon(PencilSimpleIcon, 'duotone');
export const Presentation = createIcon(PresentationChartIcon, 'duotone');
export const QrCode = createIcon(QrCodeIcon, 'duotone');
export const Receipt = createIcon(ReceiptIcon, 'duotone');
export const Rocket = createIcon(RocketLaunchIcon, 'duotone');
export const Save = createIcon(FloppyDiskIcon, 'duotone');
export const Send = createIcon(PaperPlaneTiltIcon, 'duotone');
export const Settings2 = createIcon(SlidersHorizontalIcon, 'duotone');
export const Share2 = createIcon(ShareNetworkIcon, 'duotone');
export const Shield = createIcon(ShieldIcon, 'duotone');
export const ShieldAlert = createIcon(ShieldWarningIcon, 'duotone');
export const ShieldCheck = createIcon(ShieldCheckIcon, 'duotone');
export const SlidersHorizontal = createIcon(FadersHorizontalIcon, 'duotone');
export const Star = createIcon(StarIcon, 'duotone', true);
export const Tag = createIcon(TagIcon, 'duotone');
export const Ticket = createIcon(TicketIcon, 'duotone');
export const Trash2 = createIcon(TrashIcon, 'duotone');
export const TrendingUp = createIcon(TrendUpIcon, 'duotone');
export const Trophy = createIcon(TrophyIcon, 'duotone');
export const User = createIcon(UserIcon, 'duotone');
export const UserPlus = createIcon(UserPlusIcon, 'duotone');
export const Users = createIcon(UsersThreeIcon, 'duotone');
export const Wifi = createIcon(WifiHighIcon, 'duotone');
export const WifiOff = createIcon(WifiSlashIcon, 'duotone');
export const XCircle = createIcon(XCircleIcon, 'duotone');

// Crisp bold icons for navigation arrows, chevrons, close, and small controls
export const ArrowLeft = createIcon(ArrowLeftIcon, 'bold');
export const ArrowLeftRight = createIcon(ArrowsLeftRightIcon, 'bold');
export const ArrowRight = createIcon(ArrowRightIcon, 'bold');
export const Check = createIcon(CheckIcon, 'bold');
export const ChevronDown = createIcon(CaretDownIcon, 'bold');
export const ChevronLeft = createIcon(CaretLeftIcon, 'bold');
export const ChevronRight = createIcon(CaretRightIcon, 'bold');
export const ExternalLink = createIcon(ArrowSquareOutIcon, 'bold');
export const Maximize2 = createIcon(ArrowsOutSimpleIcon, 'bold');
export const Menu = createIcon(ListIcon, 'bold');
export const Minus = createIcon(MinusIcon, 'bold');
export const Plus = createIcon(PlusIcon, 'bold');
export const RefreshCw = createIcon(ArrowsClockwiseIcon, 'bold');
export const RotateCcw = createIcon(ArrowCounterClockwiseIcon, 'bold');
export const Search = createIcon(MagnifyingGlassIcon, 'bold');
export const X = createIcon(XIcon, 'bold');
