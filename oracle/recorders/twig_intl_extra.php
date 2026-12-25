<?php
// twig/intl-extra vectors (extra/intl-extra/tests/data/intl_extra.json),
// recorded on PHP 8.4.27 with ICU 78.3 (scripts/record.sh twig-intl-extra,
// the php-icu78 service):
//
// - "templates": the templates below (edge cases of format_datetime and
//   the number filters,
//   format_date and format_time: date inputs, styles, patterns, time
//   zones, calendars, locales and errors), each rendered in its own
//   environment as IntegrationTestCase makes it, with the output or the
//   exception;
// - "fixtures": every case of Tests/Fixtures/*.test whose --CONDITION--
//   holds on ICU 78.3 and PHP 8.4, run as Twig\Test\IntegrationTestCase
//   runs it with the extensions of Tests/IntegrationTest.php;
// - "prototypes": templates rendered with IntlExtension's date and
//   number formatter prototypes (IntlExtensionTest and edge cases);
// - "skipped": the fixtures whose --CONDITION-- does not hold.
//
// As phpunit.xml.dist and the fixtures' expectations have it: the
// default time zone is UTC and the default locale en_US.UTF-8 (LANG).
// Strings are base64. Errors are "Class: message".

namespace {
require '/work/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class): void {
    $roots = [
        'Twig\\Extra\\Intl\\' => '/work/upstream/twig/intl-extra/',
        'Twig\\' => '/work/upstream/twig/twig/src/',
        'Symfony\\Component\\Intl\\' => '/work/upstream/symfony/intl/',
    ];
    foreach ($roots as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});
require_once '/work/upstream/twig/twig/src/Resources/core.php';
require_once '/work/upstream/twig/twig/src/Resources/escaper.php';

use Twig\Environment;
use Twig\Extra\Intl\IntlExtension;
use Twig\Loader\ArrayLoader;

date_default_timezone_set('UTC');
putenv('LANG=en_US.UTF-8');
Locale::setDefault('en_US_POSIX' === Locale::getDefault() ? 'en_US' : Locale::getDefault());

function error(\Throwable $e): string
{
    return base64_encode(sprintf('%s: %s', $e::class, $e->getMessage()));
}

$problems = [];
$out = ['icu' => INTL_ICU_VERSION, 'locale' => Locale::getDefault(), 'templates' => [], 'prototypes' => [], 'fixtures' => [], 'skipped' => []];

$d = "'2019-08-07 23:39:12'";
$templates = [];
// styles: every date type x time type
foreach (['none', 'short', 'medium', 'long', 'full'] as $date) {
    foreach (['none', 'short', 'medium', 'long', 'full'] as $time) {
        $templates[] = "{{ $d|format_datetime('$date', '$time') }}|{{ $d|format_datetime('$date', '$time', locale='de') }}";
    }
}
$templates = array_merge($templates, [
    // the filters' defaults and named arguments
    "{{ $d|format_datetime }}|{{ $d|format_date }}|{{ $d|format_time }}",
    "{{ $d|format_date('long') }}|{{ $d|format_time('short') }}|{{ $d|format_date(dateFormat='full') }}|{{ $d|format_time(timeFormat='full') }}",
    "{{ $d|format_datetime(dateFormat='short') }}|{{ $d|format_datetime(timeFormat='short') }}",
    "{{ $d|format_date(locale='ja') }}|{{ $d|format_time(locale='ar') }}|{{ $d|format_datetime(locale='zh_TW') }}",
    // patterns
    "{{ $d|format_datetime(pattern='yyyy-MM-dd HH:mm:ss') }}|{{ $d|format_date(pattern='EEEE d MMMM') }}|{{ $d|format_time(pattern='h:mm a') }}",
    "{{ $d|format_datetime('short', 'short', pattern='QQQ yyyy') }}|{{ $d|format_datetime(pattern='B h', locale='zh_Hant') }}",
    "{{ $d|format_datetime(pattern='') }}|{{ $d|format_datetime(pattern='zzzz', timezone='Europe/Paris') }}",
    // time zones: a name, a DateTimeZone, false (the date's own), null
    "{{ $d|format_datetime('long', 'long', timezone='America/New_York') }}|{{ $d|format_datetime('long', 'long', timezone='Asia/Kolkata', locale='hi') }}",
    "{{ $d|format_datetime('full', 'full', timezone=false) }}|{{ $d|format_datetime('full', 'full', timezone=null) }}",
    "{{ '2019-08-07 23:39:12 Europe/Berlin'|format_datetime('full', 'full') }}|{{ '2019-08-07 23:39:12 Europe/Berlin'|format_datetime('full', 'full', timezone=false) }}",
    "{{ '2019-08-07T23:39:12+05:30'|format_datetime('full', 'full') }}|{{ '2019-08-07T23:39:12+05:30'|format_datetime('full', 'full', timezone=false) }}",
    "{{ $d|format_datetime('short', 'full', timezone='GMT+03:00') }}|{{ $d|format_datetime('short', 'full', timezone='UTC') }}",
    "{{ date($d, 'Asia/Tokyo')|format_datetime('medium', 'full') }}|{{ date($d, 'Asia/Tokyo')|format_datetime('medium', 'full', timezone=false) }}",
    // date inputs: timestamps, DateTime objects, other strings
    "{{ 0|format_datetime('full', 'full') }}|{{ 1565221152|format_datetime }}|{{ '1565221152'|format_datetime }}|{{ (-86400)|format_date('full') }}|{{ 1565221152.5|format_datetime(pattern='HH:mm:ss.SSS') }}",
    "{{ date('2020-02-29 12:00:00')|format_date('full') }}|{{ '2020-02-29'|format_datetime }}|{{ '@1565221152'|format_datetime('full', 'full') }}",
    "{{ '1999-12-31 23:59:59.999'|format_datetime(pattern='yyyy-MM-dd HH:mm:ss.SSS') }}|{{ '2038-01-19 03:14:08'|format_datetime('full', 'full') }}",
    // calendars
    "{{ $d|format_datetime('full', 'none', calendar='gregorian') }}|{{ $d|format_datetime('full', 'none', calendar='traditional', locale='fr') }}",
    "{{ $d|format_datetime('full', 'none', calendar='other') }}",
    // locales
    "{{ $d|format_datetime(locale='fr_CA') }}|{{ $d|format_datetime(locale='pt-BR') }}|{{ $d|format_datetime(locale='sr_Latn') }}|{{ $d|format_datetime(locale='es_419') }}",
    "{{ $d|format_datetime(locale='ar_EG') }}|{{ $d|format_datetime(locale='fa') }}|{{ $d|format_datetime(locale='en@numbers=arab') }}",
    "{{ $d|format_datetime(locale='en_GB') }}|{{ $d|format_datetime(locale='fr_XX') }}|{{ $d|format_datetime(locale='') }}",
    // errors
    "{{ $d|format_datetime('huge') }}",
    "{{ $d|format_datetime('short', 'huge') }}",
    "{{ $d|format_date('relative_short', locale='fr') }}",
    "{{ $d|format_datetime(locale='xx') }}",
    "{{ $d|format_datetime(timezone='Mars/Base') }}",
    "{{ 'not a date'|format_datetime }}",
    "{{ $d|format_date(dateFormat=null) }}|{{ $d|format_time(timeFormat=null) }}",
    // IntlExtensionTest::testDateFormatterCacheIsBounded: 250 formatters
    "{% for i in 0..249 %}{{ $d|format_datetime('medium', 'medium', 'yyyy-MM-dd-'~i, 'UTC', 'gregorian', 'en_US') }} {% endfor %}",
    // escaping
    "{{ $d|format_datetime(pattern=\"'<b>' yyyy '&amp;'\") }}|{% autoescape false %}{{ $d|format_datetime(pattern=\"'<b>'\") }}{% endautoescape %}",    // numbers: inputs, locales, styles, types
    "{{ 12.345|format_number }}|{{ 12345.678|format_number }}|{{ -12.5|format_number }}|{{ 0|format_number }}|{{ 1234567|format_number }}",
    "{{ '12.345'|format_number }}|{{ '1e3'|format_number }}|{{ '-0'|format_number }}|{{ true|format_number }}|{{ false|format_number }}|{{ ' 12'|format_number }}",
    "{{ null|format_number }}",
    "{{ '12abc'|format_number }}",
    "{{ (1e308 * 10)|format_number }}|{{ (-1e308 * 10)|format_number }}|{{ (-1e308 * 10)|format_currency('EUR') }}",
    "{{ 12.345|format_number(locale='de') }}|{{ 12345.678|format_number(locale='fr') }}|{{ 1234567.891|format_number(locale='hi') }}|{{ 1234567.891|format_number(locale='ar_EG') }}|{{ 1234567.891|format_number(locale='de_CH') }}|{{ 1234.5|format_number(locale='') }}",
    "{{ 0.1234|format_number(style='percent') }}|{{ 0.1234|format_percent_number }}|{{ 0.1234|format_percent_number(locale='fr') }}|{{ 1234.5|format_number(style='currency') }}|{{ 1234.5|format_number(style='currency', locale='de_DE') }}|{{ 1234.5|format_currency_number(locale='ja_JP') }}|{{ 1234.5|format_currency_number(locale='fr') }}",
    "{{ 1234.5|format_decimal_number }}|{{ 12.5|format_number(type='int32') }}|{{ 2147483648|format_number(type='int32') }}|{{ 12.9|format_number(type='int64') }}|{{ 9007199254740993|format_number(type='double') }}|{{ '7.9'|format_decimal_number(type='int64') }}",
    // numbers: attributes
    "{{ 3.14159|format_number({fraction_digit: 2}) }}|{{ 3.14159|format_number({max_fraction_digit: 1}) }}|{{ 3|format_number({min_fraction_digit: 2}) }}|{{ 1234567|format_number({grouping_used: false}) }}|{{ 1234567|format_number({grouping_size: 2, secondary_grouping_size: 3}) }}",
    "{{ 2.5|format_number({rounding_mode: 'halfup', fraction_digit: 0}) }}|{{ 2.5|format_number({rounding_mode: 'halfeven', fraction_digit: 0}) }}|{{ -2.5|format_number({rounding_mode: 'floor', fraction_digit: 0}) }}|{{ 12.34|format_number({rounding_increment: 0.05}) }}|{{ 7|format_number({multiplier: 3}) }}",
    "{{ 5|format_number({format_width: 6}) }}|{{ 5|format_number({format_width: 6, padding_position: 'after_suffix'}) }}|{{ 1234.5678|format_number({significant_digits_used: true}) }}|{{ 1234.5678|format_number({max_significant_digits_used: 3}) }}|{{ 1.5|format_number({min_significant_digits_used: 4}) }}",
    "{{ 5|format_number({decimal_always_shown: true}) }}|{{ 1234.5|format_number({integer_digit: 2}) }}|{{ 5|format_number({min_integer_digit: 3}) }}|{{ 12345|format_number({max_integer_digit: 3}) }}|{{ 5|format_number({lenient_parse: true}) }}",
    "{{ '0.12'|format_percent_number({fraction_digit: '1'}) }}|{{ 2.5|format_number({fraction_digit: 0.9}) }}|{{ 2.5|format_number({fraction_digit: true}) }}|{{ 2.5|format_number({fraction_digit: null}) }}",
    "{{ 1|format_number({fraction_digit: 'x'}) }}",
    "{{ 1|format_number({fraction_digit: [1]}) }}",
    // numbers: currencies
    "{{ 1000000|format_currency('EUR') }}|{{ 1000000|format_currency('EUR', locale='de') }}|{{ 12.345|format_currency('JPY') }}|{{ 12.345|format_currency('BHD', locale='ar') }}|{{ (-5)|format_currency('USD', locale='en_CH') }}|{{ 5|format_currency('chf') }}",
    "{{ 12.345|format_currency('EUR', {rounding_mode: 'floor'}) }}|{{ 12.345|format_currency('EUR', {fraction_digit: 0}) }}|{{ 1234|format_currency('EUR', locale='pt_PT') }}|{{ 1234.5|format_currency('PTE', locale='pt_PT') }}|{{ 125000|format_currency('YEN') }}|{{ '12.5'|format_currency('EUR') }}",
    "{{ 1|format_currency('') }}",
    "{{ 1|format_currency('E1') }}",
    "{{ 'abc'|format_currency('EUR') }}",
    // numbers: errors
    "{{ 1|format_number(style='huge') }}",
    "{{ 1|format_number(type='huge') }}",
    "{{ 1|format_number({huge: 1}) }}",
    "{{ 1|format_number({rounding_mode: 'huge'}) }}",
    "{{ 1|format_number({padding_position: 'huge'}) }}",
    "{{ 1|format_number({rounding_mode: 4}) }}",
    "{{ 1|format_number(locale='xx') }}",
    "{{ 'abc'|format_number }}",
    "{{ [1]|format_number }}",
    "{{ 1|format_number(style='scientific') }}",
    "{{ 12|format_spellout_number }}",
    // names (symfony/intl's data)
    "{{ 'DE'|country_name }}|{{ 'DE'|country_name('de') }}|{{ 'ZZ'|country_name }}|{{ null|country_name }}|{{ 'de'|country_name }}|{{ 'NO'|country_name('nb') }}|{{ 'DE'|country_name('xx') }}|{{ 'DE'|country_name('') }}|{{ 12|country_name }}",
    "{{ 'EUR'|currency_name }}|{{ 'EUR'|currency_name('de') }}|{{ 'XYZ'|currency_name }}|{{ null|currency_name }}|{{ 'EUR'|currency_symbol }}|{{ 'USD'|currency_symbol('fr_CA') }}|{{ 'XYZ'|currency_symbol }}|{{ null|currency_symbol }}",
    "{{ 'en'|language_name }}|{{ 'en_AU'|language_name }}|{{ 'fr'|language_name('de') }}|{{ 'xx'|language_name }}|{{ null|language_name }}|{{ 'fr_CA'|locale_name }}|{{ 'zh_Hant_TW'|locale_name('de') }}|{{ 'xx_YY'|locale_name }}|{{ null|locale_name }}",
    "{{ 'Europe/Paris'|timezone_name }}|{{ 'Europe/Paris'|timezone_name('fr') }}|{{ 'Mars/Base'|timezone_name }}|{{ 'US/Pacific'|timezone_name }}|{{ null|timezone_name }}",
    "{{ country_timezones('FR')|join(',') }}|{{ country_timezones('DE')|join(',') }}|{{ country_timezones('ZZ')|length }}|{{ country_timezones('fr')|length }}",
    "{{ language_names('de')|length }}|{{ script_names('de')|length }}|{{ country_names('de')|length }}|{{ locale_names('de')|length }}|{{ currency_names('de')|length }}|{{ timezone_names('de')|length }}",
    "{{ country_names('de')|slice(0, 5)|join(',') }}|{{ country_names('xx')|slice(0, 3)|keys|join(',') }}|{{ script_names()|slice(0, 3)|keys|join(',') }}|{{ currency_names('ja')|slice(0, 3)|keys|join(',') }}",
    "{{ [1]|country_name }}",
    "{{ 'DE'|country_name([1]) }}",
    "{{ country_timezones(null)|length }}",
    "{{ language_names([1])|length }}",
    "{{ language_names('en_US_POSIX')|length }}",
    // IntlExtensionTest::testNumberFormatterCacheIsBounded: 250 formatters
    "{% for i in 0..249 %}{{ 1|format_number({multiplier: i + 1}, 'decimal', 'default', 'en_US') }} {% endfor %}",
]);

function environment(array $templates): Environment
{
    $twig = new Environment(new ArrayLoader($templates), ['cache' => false, 'strict_variables' => true]);
    $twig->addGlobal('global', 'global');
    $twig->addExtension(new IntlExtension());

    return $twig;
}

foreach ($templates as $template) {
    $record = ['template' => base64_encode($template)];
    try {
        $record['output'] = base64_encode(environment(['index.twig' => $template])->load('index.twig')->render([]));
    } catch (\Throwable $e) {
        $record['error'] = error($e);
    }
    $out['templates'][] = $record;
}

// "prototypes": IntlExtension($dateFormatterPrototype,
// $numberFormatterPrototype), the cases of IntlExtensionTest's prototype
// tests ("test": the test's name) and edge cases. A case gives the prototypes ("date", "number"),
// the CoreExtension time zone ("core_timezone") and steps: a template
// rendered with that extension, after "set_calendar" on the date
// prototype when the step has one. A date prototype lists in "false" the
// getters its anonymous subclass makes return false; a calendar is a
// type or an IntlCalendar ("tz", "locale", "first_day", "min_days").
// IntlExtensionTest calls the methods with DateTime objects; the
// templates give the same dates as strings, which convertDate() turns
// into the same DateTime.
function calendar(array $s): \IntlCalendar
{
    $c = \IntlCalendar::createInstance($s['tz'], $s['locale']);
    if (isset($s['first_day'])) {
        $c->setFirstDayOfWeek($s['first_day']);
    }
    if (isset($s['min_days'])) {
        $c->setMinimalDaysInFirstWeek($s['min_days']);
    }

    return $c;
}

function date_prototype(array $s): \IntlDateFormatter
{
    $calendar = $s['calendar'] ?? null;
    if (\is_array($calendar)) {
        $calendar = calendar($calendar);
    }
    $args = [$s['locale'], $s['date'], $s['time'], $s['tz'], $calendar, $s['pattern'] ?? null];
    if (empty($s['false'])) {
        return new \IntlDateFormatter(...$args);
    }
    $f = new class(...$args) extends \IntlDateFormatter {
        public array $false = [];

        public function getCalendar(): int|false
        {
            return \in_array('getCalendar', $this->false, true) ? false : parent::getCalendar();
        }

        public function getCalendarObject(): \IntlCalendar|false|null
        {
            return \in_array('getCalendarObject', $this->false, true) ? false : parent::getCalendarObject();
        }

        public function getDateType(): int|false
        {
            return \in_array('getDateType', $this->false, true) ? false : parent::getDateType();
        }

        public function getTimeType(): int|false
        {
            return \in_array('getTimeType', $this->false, true) ? false : parent::getTimeType();
        }
    };
    $f->false = $s['false'];

    return $f;
}

function number_prototype(array $s): \NumberFormatter
{
    $f = new \NumberFormatter($s['locale'], $s['style'], $s['pattern'] ?? null);
    foreach ($s['attrs'] ?? [] as [$attribute, $value]) {
        $f->setAttribute($attribute, $value);
    }
    foreach ($s['text'] ?? [] as [$attribute, $value]) {
        $f->setTextAttribute($attribute, $value);
    }
    foreach ($s['symbols'] ?? [] as [$symbol, $value]) {
        $f->setSymbol($symbol, $value);
    }

    return $f;
}

$D = \IntlDateFormatter::class;
$N = \NumberFormatter::class;
$fr = ['locale' => 'fr', 'date' => $D::FULL, 'time' => $D::FULL, 'tz' => 'Europe/Paris'];
$frNumber = ['locale' => 'fr', 'style' => $N::DECIMAL, 'text' => [[$N::POSITIVE_PREFIX, '++']], 'attrs' => [[$N::FRACTION_DIGITS, 1]]];
$nl = ['locale' => 'nl_NL', 'date' => $D::MEDIUM, 'time' => $D::MEDIUM, 'tz' => 'Europe/Amsterdam'];
$d20 = "'2020-02-20T13:37:00+00:00'";
$d22 = "'2020-02-20T22:22:00+00:00'";
$d00 = "'2020-02-20T00:00:00+00:00'";
$d19 = "'2019-08-07T23:39:12+00:00'";
$yyyy = "pattern='yyyy', timezone='UTC'";
$gregorian2021 = ['tz' => 'UTC', 'locale' => 'en_US@calendar=gregorian'];
$cases = [
    // testFormatterWithoutProto
    ['test' => 'testFormatterWithoutProto', 'steps' => ["{{ '12.3456'|format_number }}", "{{ $d20|format_datetime }}"]],
    // testFormatterWithoutProtoFallsBackToCoreExtensionTimezone
    ['test' => 'testFormatterWithoutProtoFallsBackToCoreExtensionTimezone', 'core_timezone' => 'EET', 'steps' => ["{{ $d20|format_datetime }}"]],
    // testFormatterWithoutProtoSkipTimezoneConverter
    ['test' => 'testFormatterWithoutProtoSkipTimezoneConverter', 'core_timezone' => 'EET', 'steps' => ["{{ $d20|format_datetime('medium', 'medium', '', false) }}"]],
    // testFormatterProto
    ['test' => 'testFormatterProto', 'date' => $fr, 'number' => $frNumber, 'steps' => ["{{ '12.3456'|format_number }}", "{{ $d20|format_datetime }}"]],
    // testFormatterOverridenProto
    ['test' => 'testFormatterOverridenProto', 'date' => $fr, 'number' => $frNumber, 'steps' => [
        "{{ '12.3456'|format_number({}, 'spellout', 'default', 'en_US') }}",
        "{{ $d20|format_datetime('short', 'short', 'yyyy-MM-dd HH:mm:ss', 'UTC', 'gregorian', 'en_US') }}",
    ]],
    // testFormatterProtoDoesNotOverrideExplicitFormats
    ['test' => 'testFormatterProtoDoesNotOverrideExplicitFormats', 'date' => $nl, 'steps' => ["{{ $d22|format_date }}", "{{ $d22|format_time }}", "{{ $d22|format_datetime('full', 'none') }}"]],
    // testFormatterCalendarPrecedence
    ['test' => 'testFormatterCalendarPrecedence', 'date' => ['locale' => 'th_TH', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN], 'steps' => ["{{ $d00|format_date($yyyy, calendar='traditional', locale='th_TH') }}"]],
    ['test' => 'testFormatterCalendarPrecedence', 'date' => ['locale' => 'th_TH', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::TRADITIONAL], 'steps' => ["{{ $d00|format_date($yyyy, calendar='gregorian', locale='th_TH') }}"]],
    ['test' => 'testFormatterCalendarPrecedence', 'date' => ['locale' => 'th_TH', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::TRADITIONAL], 'steps' => ["{{ $d00|format_date($yyyy, locale='th_TH') }}"]],
    ['test' => 'testFormatterCalendarPrecedence', 'date' => ['locale' => 'en_US', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => ['tz' => 'UTC', 'locale' => 'en_US@calendar=hebrew']], 'steps' => ["{{ $d00|format_date($yyyy, locale='en_US') }}"]],
    ['test' => 'testFormatterCalendarPrecedence', 'date' => ['locale' => 'th_TH', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'false' => ['getCalendar', 'getCalendarObject']], 'steps' => ["{{ $d00|format_date($yyyy, locale='th_TH') }}"]],
    ['test' => 'testFormatterCalendarPrecedence', 'steps' => ["{{ $d00|format_date($yyyy, locale='th_TH') }}"]],
    // testFormatterObjectCalendarChangesAreApplied
    ['test' => 'testFormatterObjectCalendarChangesAreApplied', 'date' => ['locale' => 'en_US', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $gregorian2021 + ['first_day' => \IntlCalendar::DOW_MONDAY, 'min_days' => 4]], 'steps' => [
        "{{ '2021-01-01T00:00:00+00:00'|format_date(pattern='Y-ww', timezone='UTC', locale='en_US') }}",
        ['set_calendar' => $gregorian2021 + ['first_day' => \IntlCalendar::DOW_SUNDAY, 'min_days' => 1], 'template' => "{{ '2021-01-01T00:00:00+00:00'|format_date(pattern='Y-ww', timezone='UTC', locale='en_US') }}"],
    ]],
    // testFormatterProtoFormatFailuresFallBackToMedium
    ['test' => 'testFormatterProtoFormatFailuresFallBackToMedium', 'date' => ['locale' => 'en_US', 'date' => $D::FULL, 'time' => $D::FULL, 'tz' => 'UTC', 'false' => ['getDateType', 'getTimeType']], 'steps' => [
        "{{ $d00|format_date(timezone='UTC', locale='en_US') }}",
        "{{ $d00|format_time(timezone='UTC', locale='en_US') }}",
        "{{ $d00|format_datetime(timezone='UTC', locale='en_US') }}",
    ]],
    // testFormatterProtoWithCustomPatternIsUsedByDefault
    ['test' => 'testFormatterProtoWithCustomPatternIsUsedByDefault', 'date' => $nl + ['calendar' => $D::GREGORIAN, 'pattern' => 'yyyy-MM-dd'], 'steps' => [
        "{{ $d22|format_datetime }}", "{{ $d22|format_date('medium') }}", "{{ $d22|format_date }}", "{{ $d22|format_time }}",
    ]],
    // testFormatterProtoPatternDoesNotOverrideAnExplicitLocale
    ['test' => 'testFormatterProtoPatternDoesNotOverrideAnExplicitLocale', 'date' => ['locale' => 'fr_FR', 'date' => $D::LONG, 'time' => $D::SHORT, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN], 'steps' => ["{{ $d19|format_datetime(timezone='UTC', locale='en_US') }}", "{{ $d19|format_datetime(timezone='UTC') }}"]],
    ['test' => 'testFormatterProtoPatternDoesNotOverrideAnExplicitLocale', 'date' => ['locale' => 'fr_FR', 'date' => $D::LONG, 'time' => $D::SHORT, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN, 'pattern' => 'yyyy-MM-dd'], 'steps' => ["{{ $d19|format_datetime(timezone='UTC', locale='en_US') }}"]],
    ['test' => 'testFormatterProtoPatternDoesNotOverrideAnExplicitLocale', 'date' => ['locale' => 'ja_JP@calendar=japanese', 'date' => $D::LONG, 'time' => $D::SHORT, 'tz' => 'UTC', 'calendar' => $D::TRADITIONAL], 'steps' => ["{{ $d19|format_datetime(timezone='UTC', locale='en_US') }}"]],
    // testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale
    ['test' => 'testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale', 'date' => ['locale' => 'fr_FR', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN, 'pattern' => 'yyyy-MM-dd'], 'steps' => ["{{ $d19|format_datetime(timezone='UTC') }}"]],
    ['test' => 'testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale', 'date' => ['locale' => 'fr_FR', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN, 'pattern' => 'EEEE d MMMM y'], 'steps' => ["{{ $d19|format_datetime(timezone='UTC') }}"]],

    // date edge cases: a pattern equal to the derived one, the actual
    // locale, NONE/NONE without a pattern, the prototype's zone, a
    // calendar object, a Gregorian prototype of a Buddhist locale
    ['date' => ['locale' => 'fr_FR', 'date' => $D::LONG, 'time' => $D::SHORT, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN, 'pattern' => (new \IntlDateFormatter('fr', $D::LONG, $D::SHORT))->getPattern()], 'steps' => ["{{ $d19|format_datetime(locale='en_US') }}", "{{ $d19|format_datetime }}", "{{ $d19|format_date }}"]],
    ['date' => ['locale' => 'de_CH', 'date' => $D::SHORT, 'time' => $D::NONE, 'tz' => 'America/New_York'], 'steps' => ["{{ $d19|format_datetime }}", "{{ $d19|format_datetime(timezone=false) }}", "{{ $d19|format_time('full') }}", "{{ $d19|format_date('none') }}"]],
    ['date' => ['locale' => 'fr_FR', 'date' => $D::NONE, 'time' => $D::NONE, 'tz' => 'UTC'], 'steps' => ["{{ $d19|format_datetime }}", "{{ $d19|format_date }}", "{{ $d19|format_datetime(pattern='EEEE') }}"]],
    ['date' => ['locale' => 'de_DE', 'date' => $D::FULL, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => ['tz' => 'Asia/Tokyo', 'locale' => 'de_DE', 'first_day' => \IntlCalendar::DOW_SATURDAY]], 'steps' => [
        "{{ $d19|format_datetime }}", "{{ $d19|format_datetime(pattern='w Y') }}", "{{ $d19|format_date('short', locale='en_US') }}", "{{ $d19|format_datetime(calendar='gregorian', pattern='w Y') }}",
    ]],
    ['date' => ['locale' => 'th_TH', 'date' => $D::LONG, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN], 'steps' => ["{{ $d19|format_datetime }}", "{{ $d19|format_datetime(locale='en_US') }}", "{{ $d19|format_date('medium') }}"]],
    ['date' => ['locale' => 'en_US', 'date' => $D::SHORT, 'time' => $D::SHORT, 'tz' => 'UTC', 'calendar' => $D::TRADITIONAL], 'steps' => ["{{ $d19|format_datetime }}", "{{ $d19|format_datetime(locale='fr') }}", "{{ $d19|format_datetime(calendar='gregorian') }}"]],
    ['date' => ['locale' => 'en_US', 'date' => $D::MEDIUM, 'time' => $D::NONE, 'tz' => 'UTC', 'calendar' => $D::GREGORIAN, 'pattern' => "'Q'Q yyyy"], 'steps' => [
        "{{ $d19|format_datetime }}",
        ['set_calendar' => $D::TRADITIONAL, 'template' => "{{ $d19|format_datetime }}"],
        ['set_calendar' => 5, 'template' => "{{ $d19|format_datetime }}"],
        ['set_calendar' => ['tz' => 'Asia/Tokyo', 'locale' => 'en_GB'], 'template' => "{{ $d19|format_datetime }}|{{ $d19|format_date('short') }}"],
    ]],

    // the CoreExtension time zone, a zone ID (EET is an abbreviation)
    ['core_timezone' => 'Europe/Helsinki', 'date' => $nl, 'steps' => ["{{ $d20|format_datetime }}", "{{ $d20|format_datetime(timezone=false) }}", "{{ $d20|format_datetime('full', 'full') }}"]],

    // number edge cases: a decimal prototype's attributes, affixes and
    // symbols on the other styles and locales; currency, percent and
    // padding prototypes
    ['number' => $frNumber, 'steps' => [
        "{{ (-1234.5678)|format_number }}|{{ 1234.5678|format_number(locale='en_US') }}|{{ 1234.5678|format_number({fraction_digit: 3}) }}|{{ 1234.5678|format_number({max_fraction_digit: 3}) }}",
        "{{ 1234.5|format_currency('EUR') }}|{{ (-1234.5)|format_currency('USD', locale='de') }}|{{ 1234.5|format_number(style='currency') }}|{{ 0.256|format_percent_number }}",
        "{{ 1234.5|format_scientific_number }}",
        "{{ 2.25|format_number({rounding_mode: 'floor'}) }}|{{ 2.25|format_number({rounding_mode: 'up', fraction_digit: 0}) }}|{{ 5|format_number({format_width: 8}) }}|{{ 1234.5|format_number({grouping_used: false}) }}|{{ 12|format_number(type='int64') }}",
    ]],
    ['number' => ['locale' => 'de_DE', 'style' => $N::CURRENCY, 'attrs' => [[$N::ROUNDING_MODE, $N::ROUND_FLOOR], [$N::GROUPING_USED, 0]], 'text' => [[$N::CURRENCY_CODE, 'USD']], 'symbols' => [[$N::CURRENCY_SYMBOL, 'EUR!'], [$N::DECIMAL_SEPARATOR_SYMBOL, '_']]], 'steps' => [
        "{{ 1234.567|format_currency('EUR') }}|{{ 1234.567|format_currency('USD') }}|{{ 1234.567|format_number }}|{{ (-1234.567)|format_number(style='currency') }}|{{ 1234.567|format_currency('JPY', locale='en_US') }}",
        "{{ 1234.567|format_number({rounding_mode: 'halfup'}) }}|{{ 0.5|format_percent_number }}|{{ 1234.567|format_currency_number }}",
    ]],
    ['number' => ['locale' => 'en_US', 'style' => $N::PERCENT, 'attrs' => [[$N::MULTIPLIER, 1000], [$N::SIGNIFICANT_DIGITS_USED, 1], [$N::MAX_SIGNIFICANT_DIGITS, 3]], 'symbols' => [[$N::PERCENT_SYMBOL, 'pc'], [$N::MINUS_SIGN_SYMBOL, '~']]], 'steps' => [
        "{{ 0.12345|format_number }}|{{ 0.12345|format_percent_number }}|{{ (-12.345)|format_number(locale='fr') }}|{{ 0.12345|format_number({significant_digits_used: false}) }}|{{ 0.12345|format_number({multiplier: 1}) }}",
    ]],
    ['number' => ['locale' => 'en_US', 'style' => $N::DECIMAL, 'attrs' => [[$N::FORMAT_WIDTH, 10], [$N::PADDING_POSITION, $N::PAD_AFTER_PREFIX], [$N::MIN_INTEGER_DIGITS, 3], [$N::ROUNDING_INCREMENT, 0.25]], 'text' => [[$N::PADDING_CHARACTER, '*'], [$N::NEGATIVE_PREFIX, '(' ], [$N::NEGATIVE_SUFFIX, ')'], [$N::POSITIVE_SUFFIX, ' +']]], 'steps' => [
        "{{ 3.14|format_number }}|{{ (-3.14)|format_number }}|{{ 3.14|format_number({padding_position: 'before_suffix'}) }}|{{ 3.14|format_currency('EUR') }}|{{ 3.14|format_number({rounding_increment: 0}) }}",
    ]],
    ['number' => ['locale' => 'ar_EG', 'style' => $N::DECIMAL], 'steps' => [
        "{{ 1234.5|format_number }}|{{ 1234.5|format_number(locale='en_US') }}|{{ (-1234.5)|format_currency('EGP', locale='en_US') }}|{{ 0.5|format_percent_number(locale='de') }}",
    ]],
    ['number' => ['locale' => 'en_US', 'style' => $N::DECIMAL, 'attrs' => [[$N::MAX_FRACTION_DIGITS, 1]]], 'steps' => [
        "{% for i in 1..3 %}{{ 1.2345|format_number }} {{ 1.2345|format_number({fraction_digit: i}) }} {% endfor %}",
    ]],
];

// The number prototypes and the time zone abbreviations of 3.32.
$en = ['locale' => 'en_US', 'style' => $N::DECIMAL];
$abbreviation = fn (string $date, string $zone = 'false') => "{{ '$date'|format_datetime(pattern='yyyy-MM-dd HH:mm xxx', timezone=$zone, locale='en_US') }}";
$cases = [
    ...$cases,
    ['test' => 'testFormatterWithTimezoneAbbreviation', 'steps' => [
        ...array_map($abbreviation, ['2020-07-01 12:00:00 EDT', '2020-07-01 12:00:00 CEST', '2020-07-01T12:00:00Z', '2020-07-01 12:00:00 PST', '2020-07-01 12:00:00 BST', '2020-07-01 12:00:00 IST', '2020-07-01 12:00:00 CET', '2020-07-01 12:00:00 EST']),
        $abbreviation('2020-07-01 16:00:00 UTC', "'EDT'"),
        $abbreviation('2020-07-01 16:00:00 UTC', "'America/Los_Angeles'"),
        $abbreviation('2020-01-01 16:00:00 UTC', "'America/Los_Angeles'"),
        $abbreviation('2020-07-01 16:00:00 UTC', "'+05:45'"),
    ]],
    ['test' => 'testFormatterWithTimezoneAbbreviationAsDefaultTimezone', 'core_timezone' => 'EDT', 'steps' => [$abbreviation('2020-07-01 16:00:00 UTC', 'null')]],
    ['test' => 'testFormatterWithTimezoneAbbreviationKeepsTheIcuNameWhenTheOffsetMatches', 'steps' => array_map(
        fn ($date) => "{{ '$date'|format_datetime(pattern='HH:mm z', timezone=false, locale='en_US') }}",
        ['2020-07-01 12:00:00 EST', '2020-01-01 12:00:00 PST', '2020-07-01 12:00:00 PST', '2020-07-01 12:00:00 EDT'],
    )],
    ['steps' => array_map(
        fn ($zone) => "{{ '2020-07-01 12:00:00 $zone'|format_datetime('full', 'full', timezone=false) }}|{{ '2020-01-01 12:00:00 $zone'|format_datetime(pattern='HH:mm VV xxx', timezone=false) }}",
        ['AST', 'BST', 'CAT', 'CST', 'EAT', 'JST', 'NST', 'SST', 'MST', 'HST', 'WET', 'MET', 'GMT', 'UTC', 'MSK'],
    )],
    ...array_map(fn ($style) => ['test' => 'testNumberFormatterProtoStyleAndLocaleAreNotInherited', 'number' => ['locale' => 'en_US', 'style' => $style], 'steps' => [
        '{{ 1234.567|format_number }}', "{{ 0.256|format_number({}, 'percent') }}", "{{ 1234.5|format_currency('EUR') }}",
        "{{ 5|format_currency('JPY') }}", "{{ 5|format_currency('EUR', {}, 'de_DE') }}", "{{ 1234.567|format_number({}, 'decimal', 'default', 'de') }}",
    ]], [$N::DECIMAL, $N::CURRENCY]),
    ['test' => 'testNumberFormatterProtoSettingsAreUsedForAllStylesAndLocales', 'number' => $en + ['attrs' => [[$N::FRACTION_DIGITS, 1], [$N::ROUNDING_MODE, $N::ROUND_DOWN]], 'symbols' => [[$N::GROUPING_SEPARATOR_SYMBOL, "'"]]], 'steps' => [
        '{{ 1234.56|format_number }}', "{{ 0.2569|format_number({}, 'percent') }}", "{{ 1234.56|format_currency('EUR') }}", "{{ 1234.56|format_number({}, 'decimal', 'default', 'de') }}",
    ]],
    ['test' => 'testNumberFormatterProtoMinimumDigitsKeepTheMaximum', 'number' => $en + ['attrs' => [[$N::MIN_INTEGER_DIGITS, 2], [$N::MIN_FRACTION_DIGITS, 2]]], 'steps' => ['{{ 7.5|format_number }}', '{{ 123.456|format_number }}']],
    ['test' => 'testNumberFormatterProtoCurrencyCodeIsNotUsedForOtherCurrencies', 'number' => ['locale' => 'en_US', 'style' => $N::CURRENCY, 'text' => [[$N::CURRENCY_CODE, 'EUR']]], 'steps' => [
        '{{ 1234.567|format_number }}', "{{ 0.256|format_number({}, 'percent') }}", "{{ (-1234.5)|format_currency('USD') }}", "{{ 1234.5|format_currency('EUR', {}, 'en_GB') }}",
    ]],
    ...array_map(fn ($code) => ['test' => 'testNumberFormatterProtoCurrencyWithoutSymbol', 'number' => ['locale' => 'en_US', 'style' => $N::CURRENCY, 'text' => [[$N::CURRENCY_CODE, $code], [$N::POSITIVE_PREFIX, ''], [$N::NEGATIVE_PREFIX, '-']]], 'steps' => [
        "{{ 1.5|format_currency('EUR') }}", "{{ (-1.5)|format_currency('EUR') }}", '{{ 1234.567|format_number }}', "{{ 0.256|format_number({}, 'percent') }}",
    ]], ['USD', 'EUR']),
    ['test' => 'testNumberFormatterProtoAffixesOnlyApplyToItsStyle', 'number' => ['locale' => 'de_DE', 'style' => $N::CURRENCY, 'text' => [[$N::POSITIVE_SUFFIX, ''], [$N::NEGATIVE_SUFFIX, '']]], 'steps' => ["{{ 1234.5|format_currency('EUR') }}", "{{ 0.256|format_number({}, 'percent') }}"]],
    ['test' => 'testNumberFormatterProtoWithRuleBasedStyle', 'number' => ['locale' => 'en_US', 'style' => $N::SPELLOUT], 'steps' => ['{{ 1234.567|format_number }}', "{{ 42|format_number({}, 'spellout') }}"]],
    ['test' => 'testNumberFormatterProtoDecimalWithMultiplier', 'number' => $en + ['attrs' => [[$N::MULTIPLIER, 100]]], 'steps' => ['{{ 0.256|format_number }}']],
    ['test' => 'testNumberFormatterProtoLocaleIsUsedWhenNoLocaleIsGiven', 'number' => $en, 'steps' => [
        ['set_locale' => 'fr_FR', 'template' => '{{ 1234.5|format_number }}'], "{{ 42|format_number({}, 'spellout') }}", "{{ 1234.5|format_number({}, 'decimal', 'default', 'fr_FR') }}",
    ]],
    ['test' => 'testNumberFormatterProtoWithPattern', 'number' => ['locale' => 'en_US', 'style' => $N::PATTERN_DECIMAL, 'pattern' => '0.00 kg'], 'steps' => ['{{ 1234.5|format_number }}']],
    ['test' => 'testNumberFormatterProtoWithPatternDoesNotDependOnTheDefaultLocaleOfThePreviousCalls', 'number' => ['locale' => 'en_US', 'style' => $N::PATTERN_DECIMAL, 'pattern' => '#,##0.00 kg'], 'steps' => [
        ['set_locale' => 'fr_FR', 'template' => '{{ 1234.5|format_number }}'], ['set_locale' => 'en_US', 'template' => "{{ 1234.5|format_number({}, 'decimal', 'default', 'de') }}"],
    ]],
    ['test' => 'testNumberFormatterProtoWithPercentPattern', 'number' => ['locale' => 'en_US', 'style' => $N::PATTERN_DECIMAL, 'pattern' => '0.00%'], 'steps' => [
        '{{ 0.256|format_number }}', "{{ 0.256|format_number({}, 'percent') }}", "{{ 0.256|format_number({}, 'decimal', 'default', 'de') }}",
    ]],
    ['test' => 'testNumberAttributesOverrideTheFormatterProto', 'number' => $en, 'steps' => ['{{ 1.5|format_number({fraction_digit: 2}) }}']],
    ['test' => 'testNumberAttributesOverrideTheFormatterProto', 'number' => $en + ['attrs' => [[$N::FRACTION_DIGITS, 3]]], 'steps' => ['{{ 1.5|format_number({fraction_digit: 2}) }}']],
    ['test' => 'testNumberFormatterCacheSkipsLongSymbols', 'number' => $en + ['symbols' => [[$N::MINUS_SIGN_SYMBOL, str_repeat('-', 5000)]]], 'steps' => ["{{ (-1)|format_number({}, 'decimal', 'default', 'en_US') }}"]],
    ['test' => 'testDateFormatterCacheSkipsLongPatterns', 'steps' => [
        "{{ $d20|format_datetime('medium', 'medium', '\\'".str_repeat('a', 5000)."\\'', 'UTC', 'gregorian', 'en_US') }}",
        "{{ $d20|format_datetime('medium', 'medium', 'yyyy-MM-dd', 'UTC', 'gregorian', 'en_US') }}",
    ]],
    ['test' => 'testCollateDependsOnTheLocale', 'steps' => ["{{ collate('chata', 'hrad', 'cs') }}", "{{ collate('chata', 'hrad', 'en') }}", "{{ collate('Öl', 'Zoo', 'de') }}", "{{ collate('Öl', 'Zoo', 'sv') }}"]],
    ['test' => 'testCollateUsesTheDefaultLocale', 'steps' => [['set_locale' => 'cs', 'template' => "{{ collate('chata', 'hrad') }}"]]],
    ['test' => 'testCollateComparesNullAsAnEmptyString', 'steps' => ["{{ collate(null, 'a', 'en') }}", "{{ collate(null, '', 'en') }}"]],
    ['test' => 'testCollateThrowsOnInvalidUtf8', 'steps' => ["{{ collate('a', \"\\xff\", 'fr') }}", "{{ collate(\"\\xff\", 'a', 'fr') }}"]],
    ['test' => 'testCollatorCacheIsBounded', 'steps' => ["{% for i in 0..249 %}{{ collate('a', 'b', 'en_US@x=' ~ i) }}{% endfor %}"]],
    ['steps' => ["{{ collate([], 'a') }}", "{{ collate(1, 2) }}|{{ collate(true, 1.5) }}|{{ collate('a', 'A', '') }}|{{ collate('a', 'b', 'nope') }}", "{{ collate('a', 'b', 'abcdefghijklmnop') }}"]],
];

foreach ($cases as $case) {
    $date = isset($case['date']) ? date_prototype($case['date']) : null;
    $number = isset($case['number']) ? number_prototype($case['number']) : null;
    $twig = new Environment(new ArrayLoader([]), ['cache' => false, 'strict_variables' => true]);
    $twig->addGlobal('global', 'global');
    $twig->addExtension(new IntlExtension($date, $number));
    if (isset($case['core_timezone'])) {
        $twig->getExtension(\Twig\Extension\CoreExtension::class)->setTimezone($case['core_timezone']);
    }
    $record = $case;
    $record['steps'] = [];
    foreach ($case['steps'] as $i => $step) {
        $step = \is_string($step) ? ['template' => $step] : $step;
        $row = ['template' => base64_encode($step['template'])];
        if (\array_key_exists('set_calendar', $step)) {
            $row['set_calendar'] = $step['set_calendar'];
            $set = \is_array($step['set_calendar']) ? calendar($step['set_calendar']) : $step['set_calendar'];
            $row['set_calendar_result'] = $date->setCalendar($set);
        }
        if (isset($step['set_locale'])) {
            $row['set_locale'] = $step['set_locale'];
            \Locale::setDefault($step['set_locale']);
        }
        $twig->setLoader(new ArrayLoader(['index.twig' => $step['template']]));
        try {
            $row['output'] = base64_encode($twig->load('index.twig')->render([]));
        } catch (\Throwable $e) {
            $row['error'] = error($e);
        }
        $record['steps'][] = $row;
    }
    \Locale::setDefault($out['locale']);
    $out['prototypes'][] = $record;
}

// Tests/IntegrationTest.php: IntegrationTestCase over Tests/Fixtures.
function parse_templates(string $test): array
{
    $templates = [];
    preg_match_all('/--TEMPLATE(?:\((.*?)\))?--(.*?)(?=\-\-TEMPLATE|$)/s', $test, $matches, \PREG_SET_ORDER);
    foreach ($matches as $match) {
        $templates[$match[1] ?: 'index.twig'] = $match[2];
    }

    return $templates;
}

function render_case(string $relative, int $i, array $sources, string $data, string $config, ?string $expected, ?string $exception, array &$problems): array
{
    $config = array_merge(['cache' => false, 'strict_variables' => true], $config ? eval($config.';') : []);
    $templates = [];
    foreach ($sources as $name => $source) {
        $templates[$name] = $source.str_repeat(' ', $i);
    }
    $twig = new Environment(new ArrayLoader($templates), $config);
    $twig->addGlobal('global', 'global');
    $twig->addExtension(new IntlExtension());
    $data = eval($data.';');
    $record = [
        'file' => $relative,
        'case' => $i,
        'templates' => array_map(fn ($name) => [base64_encode($name), base64_encode($templates[$name])], array_keys($templates)),
    ];
    if ($data) {
        $record['data'] = $data;
    }
    try {
        $output = trim($twig->load('index.twig')->render($data), "\n ");
        $record['output'] = base64_encode($output);
        if (null === $expected || trim($expected, "\n ") !== $output) {
            $problems[] = "$relative #$i: output differs from --EXPECT--";
        }
    } catch (\Exception $e) {
        $message = sprintf('%s: %s', $e::class, $e->getMessage());
        $record['error'] = base64_encode($message);
        if (null === $exception || trim($exception) !== trim($message)) {
            $problems[] = "$relative #$i: ".$message;
        }
    }

    return $record;
}

$fixtures = '/work/upstream/twig/intl-extra/Tests/Fixtures';
$files = glob($fixtures.'/*.test');
sort($files);
foreach ($files as $path) {
    $relative = substr($path, strlen($fixtures) + 1);
    $test = file_get_contents($path);
    if (preg_match('/--TEST--\s*(.*?)\s*(?:--CONDITION--\s*(.*))?\s*(?:--DEPRECATION--\s*(.*?))?\s*((?:--TEMPLATE(?:\(.*?\))?--(?:.*?))+)\s*(?:--DATA--\s*(.*))?\s*--EXCEPTION--\s*(.*)/sx', $test, $match)) {
        $out['fixtures'][] = render_case($relative, 0, parse_templates($match[4]), $match[5] ?: 'return []', '', null, $match[6], $problems);
        continue;
    }
    if (!preg_match('/--TEST--\s*(.*?)\s*(?:--CONDITION--\s*(.*))?\s*(?:--DEPRECATION--\s*(.*?))?\s*((?:--TEMPLATE(?:\(.*?\))?--(?:.*?))+)--DATA--.*?--EXPECT--.*/s', $test, $match)) {
        $problems[] = "$relative: not an output test";
        continue;
    }
    if ('' !== trim($match[2]) && !eval('return '.$match[2].';')) {
        // Written for another ICU or PHP version: IntegrationTestCase skips it.
        $out['skipped'][] = $relative;
        continue;
    }
    $sources = parse_templates($match[4]);
    preg_match_all('/--DATA--(.*?)(?:--CONFIG--(.*?))?--EXPECT--(.*?)(?=\-\-DATA\-\-|$)/s', $test, $outputs, \PREG_SET_ORDER);
    foreach ($outputs as $i => $case) {
        $out['fixtures'][] = render_case($relative, $i, $sources, $case[1], $case[2] ?? '', $case[3], null, $problems);
    }
}

if ($problems) {
    fwrite(\STDERR, implode("\n", $problems)."\n");
    exit(1);
}

echo json_encode($out, \JSON_UNESCAPED_SLASHES | \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
}
