# Run with the 2022/23, 2023/24 and 2024/25 English Premier League E0 CSVs in that order.
require 'csv'
require 'digest'

samples = []
sources = []
ARGV.each do |path|
  rows = CSV.read(path, headers: true, encoding: 'bom|utf-8')
  raise "Expected complete 380-match season: #{path}" unless rows.size == 380
  sources << [File.basename(path), Digest::SHA256.file(path).hexdigest]
  rows.each do |r|
    odds = %w[AvgCH AvgCD AvgCA].map { |name| Float(r[name]) }
    raise 'Invalid probability input' unless odds.all? { |x| x.finite? && x > 1 }
    reciprocal = odds.map { |x| 1.0 / x }
    home, _, away = reciprocal.map { |p| p / reciprocal.sum }
    underdog = home < away ? 'H' : 'A'
    samples << { p: [home, away].min, win: r['FTR'] == underdog, draw: r['FTR'] == 'D',
                 goals: Integer(r['FTHG']) + Integer(r['FTAG']), shots: Integer(r['HS']) + Integer(r['AS']) }
  end
end
raise 'Three whole seasons required' unless sources.size == 3
puts "# Independent English Premier League results reference\n\n"
puts "The three complete seasons from 2022/23 to 2024/25 contribute #{samples.size} matches. Before reading the results we selected a reference group with a pre-kick-off underdog win probability between 3% and 12% inclusive. Team strengths use the lower home/away win probability after normalising inverse closing average three-way decimal odds (AvgCH/D/A). The simulator's player attribute scale has no independently validated conversion to these odds. The market grouping gives an external outcome comparison.\n\n"
puts '| Sample | Matches | Underdog W/D/L | Underdog win % | Mean goals | Mean shots |'
puts '|---|---:|---|---:|---:|---:|'
[['Whole seasons', samples], ['3–12% group', samples.select { |r| r[:p].between?(0.03, 0.12) }]].each do |name, rows|
  wins = rows.count { |r| r[:win] }
  draws = rows.count { |r| r[:draw] }
  printf "| %s | %d | %d/%d/%d | %.2f | %.2f | %.2f |\n", name, rows.size, wins, draws, rows.size-wins-draws, 100.0*wins/rows.size, rows.sum { |r| r[:goals] }.fdiv(rows.size), rows.sum { |r| r[:shots] }.fdiv(rows.size)
end
puts "\nSource files from [Football-Data](https://www.football-data.co.uk/englandm.php). See the publisher's [field descriptions](https://www.football-data.co.uk/notes.txt).\n\n"
sources.each { |file, hash| puts "- #{file} SHA-256 `#{hash}`" }
